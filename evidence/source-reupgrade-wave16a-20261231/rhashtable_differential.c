// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential harness for Linux 7.3.7 lib/rhashtable.c.
 *
 * One implementation object (GCC oracle or genuine Rust) is linked into each
 * executable.  Both execute under this identical controlled model of the
 * object's exact extern surface.  Validation-only tooling: object copies and
 * this file never participate in the kernel build.
 *
 * The implementation uses privileged cli/sti in its bitlock irqsave path.
 * The driver rewrites only those single-byte privileged instructions to nop
 * in both validation objects before linking; every lock, atomic, preempt,
 * publication, allocation, resize, walker, and teardown state machine remains
 * the object under test.  CPU0 uses userspace's zero GS base, so the exact
 * per-CPU preempt-count RMW instructions operate on harness storage.
 */
#define _GNU_SOURCE
#include <pthread.h>
#include <sched.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stddef.h>
#include <sys/syscall.h>
#include <unistd.h>

#ifndef ARCH_GET_GS
#define ARCH_GET_GS 0x1004
#endif

#define PCPU_STRIDE 4096UL
#define PC_PREEMPT_COUNT 0x50UL
#define PREEMPT_ENABLED (1UL << 63)
#define MAX_OBJECTS 640
#define MAX_HT 10
#define MAX_ALLOCS 4096
#define MAX_REGS 2048
#define MAX_WORK 64
#define MAX_RCU 256

#define GFP_ATOMIC_U 2080U
#define GFP_KERNEL_U 3264U
#define GFP_ZERO_U 256U
#define GFP_DIRECT_RECLAIM_U 1024U
#define ERR_PTR(v) ((void *)(intptr_t)(v))
/* The kernel objects are built with kernel stack alignment, not the full
 * userspace SSE ABI alignment.  Every implementation-facing harness entry
 * realigns its frame before calling libc or using vectorized compiler code. */
#define KERNEL_ENTRY __attribute__((force_align_arg_pointer))
#define IS_ERR_VALUE_PTR(p) ((uintptr_t)(p) >= (uintptr_t)-4095UL)

/* ---- exact active-config ABI layouts ----------------------------------- */

struct list_head_h {
    struct list_head_h *next;
    struct list_head_h *prev;
};
struct callback_head_h {
    struct callback_head_h *next;
    void (*func)(struct callback_head_h *);
};
struct rhash_head_h {
    struct rhash_head_h *next;
};
struct rhlist_head_h {
    struct rhash_head_h rhead;
    struct rhlist_head_h *next;
};
struct work_struct_h {
    long data;
    struct list_head_h entry;
    void (*func)(struct work_struct_h *);
};
struct irq_work_h {
    unsigned char node_flags[16];
    void (*func)(struct irq_work_h *);
    unsigned char irqwait[8];
};
struct mutex_h {
    unsigned char storage[24];
};
struct spinlock_h {
    unsigned int storage;
};
struct bucket_table_h {
    unsigned int size;
    unsigned int nest;
    uint32_t hash_rnd;
    uint32_t pad0;
    struct list_head_h walkers;
    struct callback_head_h rcu;
    struct bucket_table_h *future_tbl;
    uint64_t pad_to_buckets;
    /* qword bucket flexible array starts here, at byte 64. */
};
struct rhashtable_h;
struct rhashtable_compare_arg_h {
    struct rhashtable_h *ht;
    const void *key;
};
typedef uint32_t (*hashfn_h)(const void *, uint32_t, uint32_t);
typedef int (*cmpfn_h)(struct rhashtable_compare_arg_h *, const void *);
struct rhashtable_params_h {
    uint16_t nelem_hint;
    uint16_t key_len;
    uint16_t key_offset;
    uint16_t head_offset;
    unsigned int max_size;
    uint16_t min_size;
    bool insecure_elasticity;
    bool automatic_shrinking;
    hashfn_h hashfn;
    hashfn_h obj_hashfn;
    cmpfn_h obj_cmpfn;
};
struct rhashtable_h {
    struct bucket_table_h *tbl;
    unsigned int key_len;
    unsigned int max_elems;
    struct rhashtable_params_h p;
    bool rhlist;
    unsigned char pad57[7];
    struct work_struct_h run_work;
    struct irq_work_h run_irq_work;
    struct mutex_h mutex;
    struct spinlock_h lock;
    int nelems;
};
struct rhltable_h {
    struct rhashtable_h ht;
};
struct rhashtable_walker_h {
    struct list_head_h list;
    struct bucket_table_h *tbl;
};
struct rhashtable_iter_h {
    struct rhashtable_h *ht;
    struct rhash_head_h *p;
    struct rhlist_head_h *list;
    struct rhashtable_walker_h walker;
    unsigned int slot;
    unsigned int skip;
    bool end_of_table;
    unsigned char pad57[7];
};

_Static_assert(sizeof(struct list_head_h) == 16, "list size");
_Static_assert(sizeof(struct callback_head_h) == 16, "rcu size");
_Static_assert(sizeof(struct rhash_head_h) == 8, "rhash size");
_Static_assert(sizeof(struct rhlist_head_h) == 16, "rhlist size");
_Static_assert(sizeof(struct work_struct_h) == 32, "work size");
_Static_assert(sizeof(struct irq_work_h) == 32, "irq work size");
_Static_assert(sizeof(struct bucket_table_h) == 64, "bucket fixed size");
_Static_assert(offsetof(struct bucket_table_h, walkers) == 16, "walkers off");
_Static_assert(offsetof(struct bucket_table_h, rcu) == 32, "rcu off");
_Static_assert(offsetof(struct bucket_table_h, future_tbl) == 48, "future off");
_Static_assert(sizeof(struct rhashtable_params_h) == 40, "params size");
_Static_assert(offsetof(struct rhashtable_params_h, hashfn) == 16, "params hashfn");
_Static_assert(sizeof(struct rhashtable_h) == 160, "rhashtable size");
_Static_assert(offsetof(struct rhashtable_h, tbl) == 0, "ht tbl");
_Static_assert(offsetof(struct rhashtable_h, key_len) == 8, "ht key len");
_Static_assert(offsetof(struct rhashtable_h, max_elems) == 12, "ht max elems");
_Static_assert(offsetof(struct rhashtable_h, p) == 16, "ht params");
_Static_assert(offsetof(struct rhashtable_h, rhlist) == 56, "ht rhlist");
_Static_assert(offsetof(struct rhashtable_h, run_work) == 64, "ht work");
_Static_assert(offsetof(struct rhashtable_h, run_irq_work) == 96, "ht irq work");
_Static_assert(offsetof(struct rhashtable_h, mutex) == 128, "ht mutex");
_Static_assert(offsetof(struct rhashtable_h, lock) == 152, "ht lock");
_Static_assert(offsetof(struct rhashtable_h, nelems) == 156, "ht nelems");
_Static_assert(sizeof(struct rhashtable_iter_h) == 64, "iter size");
_Static_assert(offsetof(struct rhashtable_iter_h, slot) == 48, "iter slot");
_Static_assert(offsetof(struct rhashtable_iter_h, skip) == 52, "iter skip");
_Static_assert(offsetof(struct rhashtable_iter_h, end_of_table) == 56, "iter end");

/* ---- implementation interface: one object linked per executable --------- */

extern void *rhashtable_insert_slow(struct rhashtable_h *, const void *, struct rhash_head_h *);
extern void *rhashtable_next_key(struct rhashtable_h *, const void *);
extern void rhashtable_walk_enter(struct rhashtable_h *, struct rhashtable_iter_h *);
extern int rhashtable_walk_start_check(struct rhashtable_iter_h *);
extern void *rhashtable_walk_next(struct rhashtable_iter_h *);
extern void *rhashtable_walk_peek(struct rhashtable_iter_h *);
extern void rhashtable_walk_stop(struct rhashtable_iter_h *);
extern void rhashtable_walk_exit(struct rhashtable_iter_h *);
extern void rhashtable_free_and_destroy(struct rhashtable_h *, void (*)(void *, void *), void *);
extern void rhashtable_destroy(struct rhashtable_h *);
extern int __rhashtable_init_noprof(struct rhashtable_h *, const struct rhashtable_params_h *, void *);
extern int __rhltable_init_noprof(struct rhltable_h *, const struct rhashtable_params_h *, void *);
extern void **__rht_bucket_nested(struct bucket_table_h *, unsigned int);
extern void **rht_bucket_nested(struct bucket_table_h *, unsigned int);
extern void **rht_bucket_nested_insert(struct rhashtable_h *, struct bucket_table_h *, unsigned int);

/* Oracle-local validation names made visible in the validation copies. */
extern uint32_t jhash(const void *, uint32_t, uint32_t);
extern uint32_t jhash2(const uint32_t *, uint32_t, uint32_t);
extern uint32_t rhashtable_jhash2(const void *, uint32_t, uint32_t);
extern int fls_long(unsigned long);
extern void rht_deferred_worker(struct work_struct_h *);
extern void rht_deferred_irq_work(struct irq_work_h *);
extern void bucket_table_free(struct bucket_table_h *);

/* ---- deterministic pointer/name canonicalization ------------------------ */

struct reg_ent {
    const void *ptr;
    size_t size;
    char name[40];
};
static struct reg_ent regs[MAX_REGS];
static unsigned int reg_count;
static struct reg_ent unknowns[MAX_REGS];
static unsigned int unknown_count;

static void register_region(const void *ptr, size_t size, const char *name)
{
    if (reg_count >= MAX_REGS) {
        fprintf(stderr, "registry overflow\n");
        exit(9);
    }
    regs[reg_count].ptr = ptr;
    regs[reg_count].size = size;
    snprintf(regs[reg_count].name, sizeof(regs[reg_count].name), "%s", name);
    reg_count++;
}

static const char *unknown_name(const void *p)
{
    for (unsigned int i = 0; i < unknown_count; i++) {
        if (unknowns[i].ptr == p)
            return unknowns[i].name;
    }
    if (unknown_count >= MAX_REGS)
        return "u-overflow";
    unknowns[unknown_count].ptr = p;
    unknowns[unknown_count].size = 1;
    snprintf(unknowns[unknown_count].name, sizeof(unknowns[unknown_count].name),
             "u%u", unknown_count);
    return unknowns[unknown_count++].name;
}

/* Allocation records are needed by canonicalization and are declared here. */
struct alloc_rec {
    void *ptr;
    size_t size;
    unsigned int id;
    unsigned int kind;
    bool freed;
};
static struct alloc_rec allocs[MAX_ALLOCS];
static unsigned int alloc_count;

static int alloc_index(const void *p, size_t *off)
{
    for (unsigned int i = alloc_count; i > 0; i--) {
        struct alloc_rec *a = &allocs[i - 1];
        uintptr_t x = (uintptr_t)p;
        uintptr_t base = (uintptr_t)a->ptr;
        if (x >= base && x < base + a->size) {
            if (off)
                *off = (size_t)(x - base);
            return (int)i - 1;
        }
    }
    return -1;
}

static const char *canon_ptr(const void *p)
{
    static char bufs[8][96];
    static unsigned int which;
    char *out = bufs[which++ & 7];

    if (!p)
        return "NULL";
    if (IS_ERR_VALUE_PTR(p)) {
        snprintf(out, 96, "ERR%ld", (long)(intptr_t)p);
        return out;
    }
    for (unsigned int i = 0; i < reg_count; i++) {
        uintptr_t x = (uintptr_t)p;
        uintptr_t base = (uintptr_t)regs[i].ptr;
        if (x >= base && x < base + regs[i].size) {
            size_t off = (size_t)(x - base);
            if (!off)
                snprintf(out, 96, "%s", regs[i].name);
            else
                snprintf(out, 96, "%s+0x%zx", regs[i].name, off);
            return out;
        }
    }
    size_t off = 0;
    int ai = alloc_index(p, &off);
    if (ai >= 0) {
        if (!off)
            snprintf(out, 96, "a%u", allocs[ai].id);
        else
            snprintf(out, 96, "a%u+0x%zx", allocs[ai].id, off);
        return out;
    }
    return unknown_name(p);
}

/* ---- deterministic logging and counters --------------------------------- */

static bool trace_enabled = true;
static unsigned long event_seq;
static unsigned long c_mutex_init, c_mutex_lock, c_mutex_unlock;
static unsigned long c_spin_lock, c_spin_unlock;
static unsigned long c_list_add_valid, c_list_del_valid;
static unsigned long c_preempt_thunk, c_memcmp_calls;
static unsigned long c_custom_hash, c_custom_cmp, c_free_cb;
static unsigned long c_kmalloc, c_kvmalloc, c_kvcache, c_free;
static unsigned long harness_failures;

static void tracef(const char *fmt, ...)
    __attribute__((format(printf, 1, 2)));
static void tracef(const char *fmt, ...)
{
    if (!trace_enabled)
        return;
    va_list ap;
    va_start(ap, fmt);
    printf("E%04lx=", event_seq++);
    vprintf(fmt, ap);
    putchar('\n');
    va_end(ap);
}

static void harness_require(bool condition, const char *what)
{
    if (!condition) {
        printf("HARNESS_FAILURE_%s=1\n", what);
        harness_failures++;
    }
}

static void dump_counters(const char *tag)
{
    printf("%s_counters mutex=%lu:%lu:%lu spin=%lu:%lu list=%lu:%lu thunk=%lu memcmp=%lu custom=%lu:%lu freecb=%lu alloc=%lu:%lu:%lu free=%lu failures=%lu\n",
           tag,
           c_mutex_init, c_mutex_lock, c_mutex_unlock,
           c_spin_lock, c_spin_unlock,
           c_list_add_valid, c_list_del_valid,
           c_preempt_thunk, c_memcmp_calls,
           c_custom_hash, c_custom_cmp, c_free_cb,
           c_kmalloc, c_kvmalloc, c_kvcache, c_free,
           harness_failures);
}

/* ---- controlled allocator model ------------------------------------------ */

static void *fake_cache_storage[28][16];
void *kmalloc_caches[28];
static bool fail_large_nonblocking;
static bool fail_all_nonblocking;

static unsigned int cache_flat_index(const void *cache)
{
    for (unsigned int i = 0; i < 28; i++)
        if ((const void *)kmalloc_caches[i] == cache)
            return i;
    return 99;
}

static void *tracked_alloc(unsigned int kind, size_t size, unsigned int gfp,
                           unsigned int cache_index)
{
    if (alloc_count >= MAX_ALLOCS) {
        fprintf(stderr, "allocation registry overflow\n");
        exit(9);
    }
    size_t rounded = (size + 63U) & ~63UL;
    void *p = aligned_alloc(64, rounded ? rounded : 64);
    if (!p) {
        fprintf(stderr, "host allocation failure\n");
        exit(9);
    }
    memset(p, (gfp & GFP_ZERO_U) ? 0 : 0xa5, rounded);
    struct alloc_rec *a = &allocs[alloc_count];
    a->ptr = p;
    a->size = size;
    a->id = alloc_count + 1;
    a->kind = kind;
    a->freed = false;
    alloc_count++;
    tracef("ALLOC kind=%u a%u size=%zu gfp=0x%x cache=%u ptr=%s",
           kind, a->id, size, gfp, cache_index, canon_ptr(p));
    return p;
}

static void tracked_free(void *p, unsigned int kind)
{
    c_free++;
    if (!p) {
        tracef("FREE kind=%u NULL", kind);
        return;
    }
    size_t off = 0;
    int ai = alloc_index(p, &off);
    if (ai < 0 || off != 0) {
        printf("HARNESS_FAILURE_bad_free kind=%u ptr=%s\n", kind, canon_ptr(p));
        harness_failures++;
        return;
    }
    struct alloc_rec *a = &allocs[ai];
    if (a->freed) {
        printf("HARNESS_FAILURE_double_free a%u kind=%u\n", a->id, kind);
        harness_failures++;
    }
    a->freed = true;
    tracef("FREE kind=%u a%u ptr=%s", kind, a->id, canon_ptr(p));
    /* Keep backing storage allocated so stale implementation reads do not
     * depend on host malloc reuse; upstream lifetime is checked logically. */
}

KERNEL_ENTRY void *__kvmalloc_node_noprof(size_t size, unsigned long align, unsigned int gfp, int node)
{
    c_kvmalloc++;
    tracef("KVREQ size=%zu align=%lu gfp=0x%x node=%d", size, align, gfp, node);
    if ((fail_large_nonblocking && !(gfp & GFP_DIRECT_RECLAIM_U) && size >= 8192) ||
        (fail_all_nonblocking && !(gfp & GFP_DIRECT_RECLAIM_U))) {
        tracef("KVFAIL size=%zu gfp=0x%x", size, gfp);
        return NULL;
    }
    return tracked_alloc(1, size, gfp, 99);
}

KERNEL_ENTRY void *__kmalloc_cache_noprof(void *cache, unsigned int gfp, size_t size)
{
    c_kvcache++;
    unsigned int flat = cache_flat_index(cache);
    return tracked_alloc(2, size, gfp, flat);
}

KERNEL_ENTRY void kfree(void *p)
{
    tracked_free(p, 2);
}
KERNEL_ENTRY void kvfree(void *p)
{
    tracked_free(p, 1);
}
KERNEL_ENTRY void kvfree_atomic(void *p)
{
    tracked_free(p, 3);
}

/* ---- controlled kernel primitive model ----------------------------------- */

unsigned char harness_percpu_area[2 * PCPU_STRIDE] __attribute__((aligned(4096)));
static uint32_t random_state = 0x2f67e921;
void *system_percpu_wq = (void *)"system_percpu_wq";

KERNEL_ENTRY uint32_t get_random_u32(void)
{
    random_state ^= random_state << 13;
    random_state ^= random_state >> 17;
    random_state ^= random_state << 5;
    tracef("RND=%08x", random_state);
    return random_state;
}

KERNEL_ENTRY void preempt_schedule_thunk(void)
{
    c_preempt_thunk++;
}

KERNEL_ENTRY int memcmp(const void *a, const void *b, size_t n)
{
    c_memcmp_calls++;
    const unsigned char *x = a, *y = b;
    for (size_t i = 0; i < n; i++) {
        if (x[i] != y[i])
            return (int)x[i] - (int)y[i];
    }
    return 0;
}

KERNEL_ENTRY void mutex_init_generic(void *m)
{
    c_mutex_init++;
    memset(m, 0, sizeof(struct mutex_h));
}
KERNEL_ENTRY void mutex_lock(void *m)
{
    c_mutex_lock++;
    unsigned long *word = m;
    while (__atomic_exchange_n(word, 1, __ATOMIC_ACQUIRE))
        sched_yield();
}
KERNEL_ENTRY void mutex_unlock(void *m)
{
    c_mutex_unlock++;
    unsigned long *word = m;
    __atomic_store_n(word, 0, __ATOMIC_RELEASE);
}

KERNEL_ENTRY void _raw_spin_lock(void *l)
{
    c_spin_lock++;
    unsigned int *word = l;
    while (__atomic_exchange_n(word, 1, __ATOMIC_ACQUIRE))
        sched_yield();
}
KERNEL_ENTRY void _raw_spin_unlock(void *l)
{
    c_spin_unlock++;
    unsigned int *word = l;
    __atomic_store_n(word, 0, __ATOMIC_RELEASE);
}

KERNEL_ENTRY bool __list_add_valid_or_report(void *new, void *prev, void *next)
{
    (void)new; (void)prev; (void)next;
    c_list_add_valid++;
    return true;
}
KERNEL_ENTRY bool __list_del_entry_valid_or_report(void *entry)
{
    (void)entry;
    c_list_del_valid++;
    return true;
}

/* Deterministic queues.  FIFO draining models completion of queued irq/work
 * items; requeued work is drained in the same explicit flush operation. */
static struct work_struct_h *workq[MAX_WORK];
static unsigned int workq_len;
static struct irq_work_h *irqw[MAX_WORK];
static unsigned int irqw_len;
static struct callback_head_h *rcuq[MAX_RCU];
static void (*rcufn[MAX_RCU])(struct callback_head_h *);
static unsigned int rcuq_len;

static bool ptr_in_array(void *const *arr, unsigned int len, const void *p)
{
    for (unsigned int i = 0; i < len; i++)
        if (arr[i] == p)
            return true;
    return false;
}

KERNEL_ENTRY int queue_work_on(int cpu, void *wq, struct work_struct_h *work)
{
    (void)wq;
    tracef("QWORK cpu=%d work=%s", cpu, canon_ptr(work));
    if (ptr_in_array((void *const *)workq, workq_len, work))
        return 0;
    harness_require(workq_len < MAX_WORK, "workq_overflow");
    if (workq_len < MAX_WORK)
        workq[workq_len++] = work;
    return 1;
}

KERNEL_ENTRY bool cancel_work_sync(struct work_struct_h *work)
{
    bool found = false;
    tracef("CANCELWORK work=%s", canon_ptr(work));
    for (unsigned int i = 0; i < workq_len; i++) {
        if (workq[i] == work) {
            memmove(&workq[i], &workq[i + 1], (workq_len - i - 1) * sizeof(workq[0]));
            workq_len--;
            found = true;
            i--;
        }
    }
    return found;
}

KERNEL_ENTRY void irq_work_queue(struct irq_work_h *work)
{
    tracef("QIRQ work=%s", canon_ptr(work));
    if (ptr_in_array((void *const *)irqw, irqw_len, work))
        return;
    harness_require(irqw_len < MAX_WORK, "irqwq_overflow");
    if (irqw_len < MAX_WORK)
        irqw[irqw_len++] = work;
}

KERNEL_ENTRY void irq_work_sync(struct irq_work_h *work)
{
    tracef("SYNCIRQ work=%s pending=%u", canon_ptr(work), irqw_len);
    /* Deterministic model: syncing this irq-work completes every currently
     * queued irq-work item in FIFO order.  Queued items schedule but do not
     * synchronously execute process work. */
    while (irqw_len) {
        struct irq_work_h *w = irqw[0];
        memmove(&irqw[0], &irqw[1], (irqw_len - 1) * sizeof(irqw[0]));
        irqw_len--;
        tracef("RUNIRQ work=%s", canon_ptr(w));
        w->func(w);
    }
}

KERNEL_ENTRY void call_rcu(struct callback_head_h *head, void (*func)(struct callback_head_h *))
{
    tracef("CALLRCU head=%s", canon_ptr(head));
    head->func = func;
    harness_require(rcuq_len < MAX_RCU, "rcuq_overflow");
    if (rcuq_len < MAX_RCU) {
        rcuq[rcuq_len] = head;
        rcufn[rcuq_len] = func;
        rcuq_len++;
    }
}

static void flush_irq_only(void)
{
    tracef("FLUSHIRQ begin len=%u", irqw_len);
    while (irqw_len) {
        struct irq_work_h *w = irqw[0];
        memmove(&irqw[0], &irqw[1], (irqw_len - 1) * sizeof(irqw[0]));
        irqw_len--;
        tracef("RUNIRQ work=%s", canon_ptr(w));
        w->func(w);
    }
}

static void flush_work_drain(void)
{
    tracef("FLUSHWORK begin len=%u", workq_len);
    while (workq_len) {
        struct work_struct_h *w = workq[0];
        memmove(&workq[0], &workq[1], (workq_len - 1) * sizeof(workq[0]));
        workq_len--;
        tracef("RUNWORK work=%s", canon_ptr(w));
        w->func(w);
    }
}

static void flush_async(void)
{
    flush_irq_only();
    flush_work_drain();
}

static void run_rcu_callbacks(void)
{
    tracef("RCURUN begin len=%u", rcuq_len);
    while (rcuq_len) {
        struct callback_head_h *h = rcuq[0];
        void (*f)(struct callback_head_h *) = rcufn[0];
        memmove(&rcuq[0], &rcuq[1], (rcuq_len - 1) * sizeof(rcuq[0]));
        memmove(&rcufn[0], &rcufn[1], (rcuq_len - 1) * sizeof(rcufn[0]));
        rcuq_len--;
        tracef("RCUCB head=%s", canon_ptr(h));
        f(h);
    }
}

/* ---- test objects and callbacks ------------------------------------------ */

struct test_obj {
    uint32_t key;
    uint32_t aux;
    struct rhlist_head_h rh;
    uint64_t payload;
};
_Static_assert(offsetof(struct test_obj, rh) == 8, "test head off");
static struct test_obj objs[MAX_OBJECTS];
static struct rhashtable_h hts[MAX_HT];
static struct rhltable_h hlts[2];

static int object_index(const void *base)
{
    uintptr_t p = (uintptr_t)base;
    uintptr_t start = (uintptr_t)objs;
    if (p < start || p >= start + sizeof(objs) || (p - start) % sizeof(objs[0]))
        return -1;
    return (int)((p - start) / sizeof(objs[0]));
}

static const char *object_desc(const void *base)
{
    static char bufs[6][80];
    static unsigned int which;
    char *out = bufs[which++ % 6];
    int idx = object_index(base);
    if (idx >= 0) {
        snprintf(out, 80, "obj%d/key%u", idx, objs[idx].key);
        return out;
    }
    snprintf(out, 80, "%s", canon_ptr(base));
    return out;
}

static unsigned long *bucket_cell(struct bucket_table_h *tbl, unsigned int hash);

/* Harness-side removal used only to create realistic shrink workloads.  It
 * scans the exact bucket-chain representation and unlinks the object; the
 * implementation under test is then responsible for the queued shrink worker,
 * migration, publication, RCU teardown, and final shape. */
static int harness_remove_object_scan(struct rhashtable_h *ht, void *base)
{
    struct rhash_head_h *target = (struct rhash_head_h *)((char *)base + ht->p.head_offset);
    struct bucket_table_h *tbl = ht->tbl;
    while (tbl) {
        for (unsigned int i = 0; i < tbl->size; i++) {
            unsigned long *cell = bucket_cell(tbl, i);
            if (!cell)
                continue;
            unsigned long *pprev = cell;
            struct rhash_head_h *cur = (struct rhash_head_h *)(*cell & ~1UL);
            while ((uintptr_t)cur && !((uintptr_t)cur & 1)) {
                struct rhash_head_h *next = cur->next;
                if (cur == target) {
                    if (pprev == cell)
                        *pprev = ((uintptr_t)next & 1) ? 0 : (unsigned long)next;
                    else
                        *pprev = (unsigned long)next;
                    ht->nelems--;
                    if (ht->p.automatic_shrinking &&
                        ht->nelems < (int)(tbl->size * 3 / 10) && tbl->size > ht->p.min_size)
                        irq_work_queue(&ht->run_irq_work);
                    return 0;
                }
                pprev = (unsigned long *)&cur->next;
                cur = next;
            }
        }
        tbl = tbl->future_tbl;
    }
    return -2;
}

static void print_ptr_result(const char *tag, const void *p)
{
    if (!p || IS_ERR_VALUE_PTR(p)) {
        printf("%s=%s\n", tag, canon_ptr(p));
        return;
    }
    printf("%s=%s\n", tag, object_desc(p));
}

KERNEL_ENTRY static uint32_t custom_const_hash(const void *data, uint32_t len, uint32_t seed)
{
    (void)data; (void)len; (void)seed;
    c_custom_hash++;
    return 0;
}

KERNEL_ENTRY static uint32_t custom_key_hash(const void *data, uint32_t len, uint32_t seed)
{
    (void)len; (void)seed;
    c_custom_hash++;
    const struct test_obj *obj = data;
    return obj->key * 2654435761U;
}

KERNEL_ENTRY static int custom_obj_cmp(struct rhashtable_compare_arg_h *arg, const void *objptr)
{
    c_custom_cmp++;
    const struct test_obj *obj = objptr;
    uint32_t key = *(const uint32_t *)arg->key;
    return obj->key == key ? 0 : 1;
}

KERNEL_ENTRY static void free_obj_cb(void *ptr, void *arg)
{
    (void)arg;
    c_free_cb++;
    printf("FREEOBJ=%s\n", object_desc(ptr));
}

/* ---- independent structural inspection ----------------------------------- */

static unsigned long *bucket_cell_direct(struct bucket_table_h *tbl, unsigned int hash)
{
    return (unsigned long *)((char *)tbl + 64 + (size_t)hash * 8);
}

static unsigned long *bucket_cell(struct bucket_table_h *tbl, unsigned int hash)
{
    if (!tbl->nest)
        return bucket_cell_direct(tbl, hash);
    unsigned int nest = tbl->nest;
    unsigned int index = hash & ((1U << nest) - 1);
    unsigned int size = tbl->size >> nest;
    unsigned long *top = *(unsigned long **)((char *)tbl + 64);
    unsigned long *ntbl = top;
    hash >>= nest;
    if (!ntbl)
        return NULL;
    ntbl = (unsigned long *)ntbl[index];
    while (ntbl && size > 512) {
        index = hash & 511;
        ntbl = (unsigned long *)ntbl[index];
        size >>= 9;
        hash >>= 9;
    }
    return ntbl ? &ntbl[hash] : NULL;
}

static void print_chain_at(struct rhashtable_h *ht, unsigned long *cell)
{
    unsigned long value = *cell & ~1UL;
    struct rhash_head_h *he = (struct rhash_head_h *)value;
    bool first = true;
    if (!value) {
        printf("empty");
        return;
    }
    while ((uintptr_t)he && !((uintptr_t)he & 1)) {
        if (!first)
            printf(">");
        first = false;
        void *base = (char *)he - ht->p.head_offset;
        if (!ht->rhlist) {
            printf("%s", object_desc(base));
        } else {
            struct rhlist_head_h *list = (struct rhlist_head_h *)he;
            bool df = true;
            printf("{");
            while (list) {
                if (!df)
                    printf("|");
                df = false;
                printf("%s", object_desc((char *)list - ht->p.head_offset));
                list = list->next;
            }
            printf("}");
        }
        he = he->next;
    }
    if (first)
        printf("badnulls");
}

static uint64_t shape_mix(uint64_t h, uint64_t v)
{
    h ^= v + 0x9e3779b97f4a7c15ULL + (h << 6) + (h >> 2);
    h *= 1099511628211ULL;
    return h;
}

/* Compact canonical shape for large tables: exact bucket index, object order,
 * object identity/key, and duplicate-list structure, without hundreds of
 * output lines. */
static void print_table_shape(struct rhashtable_h *ht, struct bucket_table_h *cur,
                              unsigned int walkers)
{
    uint64_t shape = 1469598103934665603ULL;
    unsigned int nonempty = 0, nodes = 0, duplicates = 0;
    shape = shape_mix(shape, cur->size);
    shape = shape_mix(shape, cur->nest);
    shape = shape_mix(shape, cur->hash_rnd);
    for (unsigned int i = 0; i < cur->size; i++) {
        unsigned long *cell = bucket_cell(cur, i);
        if (!cell)
            continue;
        unsigned long value = *cell & ~1UL;
        struct rhash_head_h *he = (struct rhash_head_h *)value;
        if (!value)
            continue;
        nonempty++;
        shape = shape_mix(shape, i);
        while ((uintptr_t)he && !((uintptr_t)he & 1)) {
            nodes++;
            void *base = (char *)he - ht->p.head_offset;
            int idx = object_index(base);
            shape = shape_mix(shape, 0x1000 + (idx < 0 ? 0xffff : (unsigned)idx));
            if (idx >= 0)
                shape = shape_mix(shape, objs[idx].key);
            if (ht->rhlist) {
                struct rhlist_head_h *list = ((struct rhlist_head_h *)he)->next;
                while (list) {
                    duplicates++;
                    void *dbase = (char *)list - ht->p.head_offset;
                    int didx = object_index(dbase);
                    shape = shape_mix(shape, 0x2000 + (didx < 0 ? 0xffff : (unsigned)didx));
                    if (didx >= 0)
                        shape = shape_mix(shape, objs[didx].key);
                    list = list->next;
                }
            }
            he = he->next;
        }
    }
    printf("table_shape size=%u nest=%u rnd=%08x walkers=%u nonempty=%u nodes=%u dups=%u shape=%016lx\n",
           cur->size, cur->nest, cur->hash_rnd, walkers, nonempty, nodes, duplicates, shape);
}

static void print_table(struct rhashtable_h *ht, struct bucket_table_h *tbl,
                        unsigned int depth)
{
    for (struct bucket_table_h *cur = tbl; cur; cur = cur->future_tbl) {
        unsigned int walkers = 0;
        for (struct list_head_h *l = cur->walkers.next; l && l != &cur->walkers; l = l->next)
            walkers++;
        printf("%s_table%u=%s size=%u nest=%u rnd=%08x future=%s walkers=%u\n",
               depth ? "chain" : "ht", depth, canon_ptr(cur), cur->size, cur->nest,
               cur->hash_rnd, cur->future_tbl ? canon_ptr(cur->future_tbl) : "NULL",
               walkers);
        if (cur->size > 64) {
            print_table_shape(ht, cur, walkers);
        } else {
            unsigned int nonempty = 0;
            for (unsigned int i = 0; i < cur->size; i++) {
                unsigned long *cell = bucket_cell(cur, i);
                if (!cell)
                    continue;
                unsigned long v = *cell & ~1UL;
                if (!v)
                    continue;
                nonempty++;
                printf("bucket%u=", i);
                print_chain_at(ht, cell);
                printf("\n");
            }
            printf("table_nonempty=%u\n", nonempty);
        }
        depth++;
    }
}

static const char *hashfn_name(const void *fn)
{
    if (fn == (const void *)jhash)
        return "jhash";
    if (fn == (const void *)rhashtable_jhash2)
        return "rhashtable_jhash2";
    if (fn == (const void *)custom_const_hash)
        return "custom_const";
    if (fn == (const void *)custom_key_hash)
        return "custom_key";
    if (!fn)
        return "NULL";
    return "other";
}

static void print_ht_state(const char *tag, struct rhashtable_h *ht)
{
    printf("%s ht=%s key_len=%u max_elems=%u rhlist=%u nelems=%d tbl=%s\n",
           tag, canon_ptr(ht), ht->key_len, ht->max_elems, ht->rhlist ? 1 : 0,
           ht->nelems, canon_ptr(ht->tbl));
    printf("%s_params hint=%u key_len=%u key_off=%u head_off=%u max_size=%u min_size=%u insecure=%u autoshrink=%u hash=%s objhash=%s objcmp=%s\n",
           tag, ht->p.nelem_hint, ht->p.key_len, ht->p.key_offset, ht->p.head_offset,
           ht->p.max_size, ht->p.min_size, ht->p.insecure_elasticity ? 1 : 0,
           ht->p.automatic_shrinking ? 1 : 0,
           hashfn_name((const void *)ht->p.hashfn),
           hashfn_name((const void *)ht->p.obj_hashfn),
           ht->p.obj_cmpfn == custom_obj_cmp ? "custom_cmp" :
           ht->p.obj_cmpfn ? "other_cmp" : "NULL");
    printf("%s_work data=0x%lx entryself=%u func=%s irqfunc=%s\n", tag,
           (unsigned long)ht->run_work.data,
           ht->run_work.entry.next == &ht->run_work.entry &&
           ht->run_work.entry.prev == &ht->run_work.entry,
           ht->run_work.func == rht_deferred_worker ? "worker" : "other",
           ht->run_irq_work.func == rht_deferred_irq_work ? "irqworker" : "other");
    print_table(ht, ht->tbl, 0);
}

static void print_iter(const char *tag, struct rhashtable_iter_h *it)
{
    printf("%s iter slot=%u skip=%u end=%u p=%s list=%s walker_tbl=%s\n",
           tag, it->slot, it->skip, it->end_of_table ? 1 : 0,
           canon_ptr(it->p), canon_ptr(it->list), canon_ptr(it->walker.tbl));
}

/* ---- initialization helpers ---------------------------------------------- */

static void base_params(struct rhashtable_params_h *p)
{
    memset(p, 0, sizeof(*p));
    p->key_len = 4;
    p->key_offset = 0;
    p->head_offset = offsetof(struct test_obj, rh);
}

static int init_plain(struct rhashtable_h *ht, struct rhashtable_params_h *p)
{
    memset(ht, 0x5a, sizeof(*ht));
    return __rhashtable_init_noprof(ht, p, NULL);
}

static void reset_async_model(void)
{
    workq_len = 0;
    irqw_len = 0;
    rcuq_len = 0;
    fail_large_nonblocking = false;
    fail_all_nonblocking = false;
}

static void init_environment(void)
{
    memset(harness_percpu_area, 0, sizeof(harness_percpu_area));
    *(unsigned long *)(harness_percpu_area + PC_PREEMPT_COUNT) = PREEMPT_ENABLED;
    *(unsigned long *)(harness_percpu_area + PCPU_STRIDE + PC_PREEMPT_COUNT) = PREEMPT_ENABLED;
    unsigned long gsbase = 1;
    long rc = syscall(SYS_arch_prctl, ARCH_GET_GS, &gsbase);
    harness_require(rc == 0 && gsbase == 0, "gs0");
    for (unsigned int i = 0; i < 28; i++)
        kmalloc_caches[i] = fake_cache_storage[i];
    for (unsigned int i = 0; i < MAX_OBJECTS; i++) {
        objs[i].key = 1000 + i * 17;
        objs[i].aux = 0x51500000U + i;
        objs[i].payload = 0xabc0000000UL + i;
        char name[24];
        snprintf(name, sizeof(name), "obj%u", i);
        register_region(&objs[i], sizeof(objs[i]), strdup(name));
    }
    for (unsigned int i = 0; i < MAX_HT; i++) {
        char name[24];
        snprintf(name, sizeof(name), "ht%u", i);
        register_region(&hts[i], sizeof(hts[i]), strdup(name));
    }
    for (unsigned int i = 0; i < 2; i++) {
        char name[24];
        snprintf(name, sizeof(name), "hlt%u", i);
        register_region(&hlts[i], sizeof(hlts[i]), strdup(name));
    }
}

/* Use static names rather than strdup allocation identity for output. */
static void register_static_names(void)
{
    /* Regions were registered in init_environment; their byte identity is what
     * matters.  strdup allocations themselves are never canonicalized. */
}

/* ---- phases ---------------------------------------------------------------- */

static void phase_hash_vectors(void)
{
    printf("PHASE_hash_vectors=1\n");
    static const unsigned char bytes[] = {
        0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
    };
    static const uint32_t words[] = {
        0x00000000,0x11111111,0x89abcdef,0xdeadbeef,0x12345678,0xffffffff,0x00010002
    };
    for (uint32_t len = 0; len <= 15; len++)
        printf("jhash_%u=%08x\n", len, jhash(bytes, len, 0x12345678U + len));
    for (uint32_t len = 0; len <= 7; len++)
        printf("jhash2_%u=%08x\n", len, jhash2(words, len, 0x87654321U + len));
    printf("wrapper=%08x\n", rhashtable_jhash2(words, 4, 55));
    unsigned long vals[] = {0,1,2,3,4,0x100,0x80000000UL,0x100000000UL,~0UL};
    for (unsigned int i = 0; i < sizeof(vals)/sizeof(vals[0]); i++)
        printf("fls_%u=%d\n", i, fls_long(vals[i]));
}

static void phase_init_matrix(void)
{
    printf("PHASE_init_matrix=1\n");
    struct rhashtable_params_h p;

    base_params(&p);
    tracef("CASE init_default");
    int rc = init_plain(&hts[0], &p);
    printf("init_default_rc=%d\n", rc);
    print_ht_state("init_default", &hts[0]);
    rhashtable_destroy(&hts[0]);
    run_rcu_callbacks();

    base_params(&p);
    p.key_len = 5;
    p.nelem_hint = 17;
    p.min_size = 3;
    p.max_size = 17;
    p.insecure_elasticity = true;
    p.automatic_shrinking = true;
    tracef("CASE init_unaligned");
    rc = init_plain(&hts[1], &p);
    printf("init_unaligned_rc=%d\n", rc);
    print_ht_state("init_unaligned", &hts[1]);
    rhashtable_destroy(&hts[1]);
    run_rcu_callbacks();

    memset(&p, 0, sizeof(p));
    p.head_offset = offsetof(struct test_obj, rh);
    tracef("CASE init_invalid_empty");
    rc = init_plain(&hts[2], &p);
    printf("init_invalid_empty_rc=%d\n", rc);

    memset(&p, 0, sizeof(p));
    p.head_offset = offsetof(struct test_obj, rh);
    p.obj_hashfn = custom_key_hash;
    p.obj_cmpfn = custom_obj_cmp;
    tracef("CASE init_custom_objhash");
    rc = init_plain(&hts[3], &p);
    printf("init_custom_objhash_rc=%d\n", rc);
    print_ht_state("init_custom_objhash", &hts[3]);
    rhashtable_destroy(&hts[3]);
    run_rcu_callbacks();

    memset(&p, 0, sizeof(p));
    p.key_len = 4;
    p.head_offset = offsetof(struct test_obj, rh);
    p.obj_hashfn = custom_key_hash;
    tracef("CASE init_invalid_cmp");
    rc = init_plain(&hts[4], &p);
    printf("init_invalid_cmp_rc=%d\n", rc);

    base_params(&p);
    p.nelem_hint = 17;
    p.min_size = 5;
    p.max_size = 1000;
    tracef("CASE init_rounding");
    rc = init_plain(&hts[9], &p);
    printf("init_rounding_rc=%d\n", rc);
    print_ht_state("init_rounding", &hts[9]);
    rhashtable_destroy(&hts[9]);
    run_rcu_callbacks();
}

static void phase_basic_insert_next(void)
{
    printf("PHASE_basic_insert_next=1\n");
    struct rhashtable_params_h p;
    base_params(&p);
    p.nelem_hint = 8;
    int rc = init_plain(&hts[0], &p);
    printf("basic_init_rc=%d\n", rc);

    for (unsigned int i = 0; i < 8; i++) {
        void *ret = rhashtable_insert_slow(&hts[0], NULL, &objs[i].rh.rhead);
        printf("insert_%u=", i);
        print_ptr_result("ret", ret);
    }
    print_ht_state("basic_after_insert", &hts[0]);

    objs[8].key = objs[3].key;
    void *dup = rhashtable_insert_slow(&hts[0], &objs[8].key, &objs[8].rh.rhead);
    print_ptr_result("duplicate_insert_result", dup);

    const void *key = NULL;
    for (unsigned int i = 0; i < 20; i++) {
        void *next = rhashtable_next_key(&hts[0], key);
        print_ptr_result("next_key_step", next);
        if (!next || IS_ERR_VALUE_PTR(next))
            break;
        key = next;
    }
    uint32_t missing = 0x7fffffffU;
    print_ptr_result("next_missing", rhashtable_next_key(&hts[0], &missing));

    rhashtable_destroy(&hts[0]);
    run_rcu_callbacks();
}

static void walk_sequence(const char *tag, struct rhashtable_iter_h *it)
{
    int rc = rhashtable_walk_start_check(it);
    printf("%s_start_rc=%d\n", tag, rc);
    print_iter(tag, it);
    for (unsigned int i = 0; i < 20; i++) {
        void *peek = rhashtable_walk_peek(it);
        print_ptr_result("walk_peek", peek);
        void *next = rhashtable_walk_next(it);
        print_ptr_result("walk_next", next);
        print_iter("walk_state", it);
        if (!next || IS_ERR_VALUE_PTR(next))
            break;
    }
    rhashtable_walk_stop(it);
    print_iter("walk_after_stop", it);
}

static void phase_walk_regular(void)
{
    printf("PHASE_walk_regular=1\n");
    struct rhashtable_params_h p;
    memset(&p, 0, sizeof(p));
    p.head_offset = offsetof(struct test_obj, rh);
    p.obj_hashfn = custom_const_hash;
    p.obj_cmpfn = custom_obj_cmp;
    p.insecure_elasticity = true;
    p.min_size = 4;
    int rc = init_plain(&hts[1], &p);
    printf("walk_init_rc=%d\n", rc);
    for (unsigned int i = 0; i < 6; i++) {
        void *ret = rhashtable_insert_slow(&hts[1], NULL, &objs[i].rh.rhead);
        print_ptr_result("walk_insert", ret);
    }
    print_ht_state("walk_before", &hts[1]);
    struct rhashtable_iter_h it;
    memset(&it, 0xa5, sizeof(it));
    rhashtable_walk_enter(&hts[1], &it);
    print_iter("walk_entered", &it);
    walk_sequence("regular", &it);
    rhashtable_walk_exit(&it);
    rhashtable_destroy(&hts[1]);
    run_rcu_callbacks();
}

static void phase_future_insert_failure(void)
{
    printf("PHASE_future_insert_failure=1\n");
    struct rhashtable_params_h p;
    base_params(&p);
    p.nelem_hint = 1;
    p.min_size = 4;
    p.insecure_elasticity = false;
    int rc = init_plain(&hts[2], &p);
    printf("future_init_rc=%d\n", rc);

    for (unsigned int i = 0; i < 4; i++) {
        void *ret = rhashtable_insert_slow(&hts[2], NULL, &objs[i].rh.rhead);
        print_ptr_result("future_first_insert", ret);
    }
    printf("future_before_extra=1\n");
    print_ht_state("future_before_extra", &hts[2]);
    void *ret = rhashtable_insert_slow(&hts[2], NULL, &objs[4].rh.rhead);
    print_ptr_result("future_overfull_insert", ret);
    print_ht_state("future_overfull", &hts[2]);
    ret = rhashtable_insert_slow(&hts[2], NULL, &objs[5].rh.rhead);
    print_ptr_result("future_insert_result", ret);
    printf("future_with_unmigrated=1\n");
    print_ht_state("future_with_unmigrated", &hts[2]);
    print_ptr_result("next_key_across_future", rhashtable_next_key(&hts[2], &objs[0].key));
    flush_async();
    printf("future_after_flush=1\n");
    print_ht_state("future_after_flush", &hts[2]);
    rhashtable_destroy(&hts[2]);
    run_rcu_callbacks();

    /* Allocation-failure path: insertion succeeds, the rehash allocation can
     * fail, and the overloaded slow-insert return still reports -ENOMEM. */
    reset_async_model();
    rc = init_plain(&hts[3], &p);
    printf("fail_init_rc=%d\n", rc);
    for (unsigned int i = 0; i < 5; i++)
        rhashtable_insert_slow(&hts[3], NULL, &objs[i].rh.rhead);
    fail_all_nonblocking = true;
    ret = rhashtable_insert_slow(&hts[3], NULL, &objs[5].rh.rhead);
    print_ptr_result("allocfail_insert_result", ret);
    print_ht_state("allocfail_before_flush", &hts[3]);
    fail_all_nonblocking = false;
    flush_async();
    print_ht_state("allocfail_after_flush", &hts[3]);
    rhashtable_destroy(&hts[3]);
    run_rcu_callbacks();
}

static void phase_rhlist(void)
{
    printf("PHASE_rhlist=1\n");
    struct rhashtable_params_h p;
    memset(&p, 0, sizeof(p));
    p.head_offset = offsetof(struct test_obj, rh);
    p.obj_hashfn = custom_const_hash;
    p.obj_cmpfn = custom_obj_cmp;
    p.insecure_elasticity = true;
    memset(&hlts[0], 0x5a, sizeof(hlts[0]));
    int rc = __rhltable_init_noprof(&hlts[0], &p, NULL);
    printf("rhltable_init_rc=%d\n", rc);
    struct rhashtable_h *ht = &hlts[0].ht;

    objs[10].key = 77;
    objs[11].key = 77;
    objs[12].key = 88;
    objs[13].key = 77;
    print_ptr_result("rhl_insert0", rhashtable_insert_slow(ht, &objs[10].key, &objs[10].rh.rhead));
    print_ptr_result("rhl_insertdup1", rhashtable_insert_slow(ht, &objs[11].key, &objs[11].rh.rhead));
    print_ptr_result("rhl_insert2", rhashtable_insert_slow(ht, &objs[12].key, &objs[12].rh.rhead));
    print_ptr_result("rhl_insertdup3", rhashtable_insert_slow(ht, &objs[13].key, &objs[13].rh.rhead));
    print_ht_state("rhl_after_insert", ht);

    struct rhashtable_iter_h it;
    memset(&it, 0xa5, sizeof(it));
    rhashtable_walk_enter(ht, &it);
    walk_sequence("rhl", &it);
    rhashtable_walk_exit(&it);

    printf("rhl_free_begin=1\n");
    rhashtable_free_and_destroy(ht, free_obj_cb, NULL);
    printf("rhl_free_end=1\n");
    run_rcu_callbacks();
}

static void phase_walk_resize_rcu(void)
{
    printf("PHASE_walk_resize_rcu=1\n");
    struct rhashtable_params_h p;
    base_params(&p);
    p.nelem_hint = 1;
    p.min_size = 4;
    p.insecure_elasticity = true;
    int rc = init_plain(&hts[4], &p);
    printf("wr_init_rc=%d\n", rc);
    for (unsigned int i = 0; i < 3; i++)
        rhashtable_insert_slow(&hts[4], NULL, &objs[i].rh.rhead);

    struct rhashtable_iter_h it;
    memset(&it, 0xa5, sizeof(it));
    rhashtable_walk_enter(&hts[4], &it);
    int start = rhashtable_walk_start_check(&it);
    printf("wr_start=%d\n", start);
    void *first = rhashtable_walk_next(&it);
    print_ptr_result("wr_first", first);

    /* The walker is active and therefore unlinked.  A resize while it is
     * active leaves walker.tbl pointing at the old table; call_rcu marking
     * then controls walk_stop's relink decision. */
    void *ret = rhashtable_insert_slow(&hts[4], NULL, &objs[3].rh.rhead);
    print_ptr_result("wr_trigger_insert", ret);
    flush_async();
    print_iter("wr_before_stop", &it);
    rhashtable_walk_stop(&it);
    print_iter("wr_after_stop", &it);
    rhashtable_walk_exit(&it);
    run_rcu_callbacks();
    print_ht_state("wr_final", &hts[4]);
    rhashtable_destroy(&hts[4]);
}

static void phase_nested_growth(void)
{
    printf("PHASE_nested_growth=1\n");
    reset_async_model();
    trace_enabled = false;
    struct rhashtable_params_h p;
    base_params(&p);
    p.nelem_hint = 1;
    p.min_size = 4;
    p.max_size = 1024;
    p.insecure_elasticity = false;
    int rc = init_plain(&hts[5], &p);
    printf("nested_init_rc=%d\n", rc);

    bool saw512 = false;
    bool hold_async = false;
    bool printed_nested_future = false;
    unsigned int error_inserts = 0;
    for (unsigned int i = 0; i < 520; i++) {
        if (!saw512 && hts[5].tbl && hts[5].tbl->size == 512) {
            fail_large_nonblocking = true;
            saw512 = true;
            hold_async = true;
        }
        void *ret = rhashtable_insert_slow(&hts[5], NULL, &objs[i].rh.rhead);
        if (ret)
            error_inserts++;
        if (!printed_nested_future && hts[5].tbl && hts[5].tbl->future_tbl &&
            hts[5].tbl->future_tbl->nest) {
            trace_enabled = true;
            printf("nested_future_seen insert=%u\n", i);
            print_ht_state("nested_future", &hts[5]);
            trace_enabled = false;
            printed_nested_future = true;
        }
        if (!hold_async)
            flush_async();
    }
    fail_large_nonblocking = false;
    flush_async();
    trace_enabled = true;
    printf("nested_error_inserts=%u saw512=%u nestedfuture=%u\n",
           error_inserts, saw512 ? 1 : 0, printed_nested_future ? 1 : 0);
    print_ht_state("nested_final", &hts[5]);
    run_rcu_callbacks();
    print_ht_state("nested_after_rcu", &hts[5]);
    trace_enabled = false;
    rhashtable_destroy(&hts[5]);
    run_rcu_callbacks();
    trace_enabled = true;
    printf("nested_destroyed=1\n");
}

static void phase_shrink_automatic(void)
{
    printf("PHASE_shrink_automatic=1\n");
    reset_async_model();
    struct rhashtable_params_h p;
    base_params(&p);
    p.nelem_hint = 1;
    p.min_size = 4;
    p.automatic_shrinking = true;
    int rc = init_plain(&hts[7], &p);
    printf("shrink_init_rc=%d\n", rc);
    for (unsigned int i = 520; i < 540; i++) {
        rhashtable_insert_slow(&hts[7], NULL, &objs[i].rh.rhead);
        flush_async();
    }
    print_ht_state("shrink_before_delete", &hts[7]);
    unsigned int removed = 0;
    for (unsigned int i = 520; i < 540 && hts[7].nelems > 8; i++) {
        int rrc = harness_remove_object_scan(&hts[7], &objs[i]);
        if (rrc == 0)
            removed++;
        flush_async();
    }
    printf("shrink_removed=%u nelems=%d\n", removed, hts[7].nelems);
    print_ht_state("shrink_after_delete", &hts[7]);
    rhashtable_free_and_destroy(&hts[7], free_obj_cb, NULL);
    run_rcu_callbacks();
}

static void phase_walk_resize_eagain(void)
{
    printf("PHASE_walk_resize_eagain=1\n");
    reset_async_model();
    struct rhashtable_params_h p;
    base_params(&p);
    p.nelem_hint = 1;
    p.min_size = 4;
    int rc = init_plain(&hts[8], &p);
    printf("wre_init_rc=%d\n", rc);
    for (unsigned int i = 540; i < 543; i++)
        rhashtable_insert_slow(&hts[8], NULL, &objs[i].rh.rhead);
    struct rhashtable_iter_h it;
    memset(&it, 0xa5, sizeof(it));
    rhashtable_walk_enter(&hts[8], &it);
    printf("wre_start_rc=%d\n", rhashtable_walk_start_check(&it));
    /* Do not consume an object before resizing: iter.p is null, so the next
     * call must scan the emptied old table, observe its future link, and
     * report upstream's EAGAIN restart edge. */
    for (unsigned int i = 543; i < 549; i++)
        rhashtable_insert_slow(&hts[8], NULL, &objs[i].rh.rhead);
    flush_async();
    print_ht_state("wre_resized_table", &hts[8]);
    print_ptr_result("wre_resize_next", rhashtable_walk_next(&it));
    print_iter("wre_after_resize_next", &it);
    print_ptr_result("wre_restarted_next", rhashtable_walk_next(&it));
    print_iter("wre_after_restart", &it);
    rhashtable_walk_stop(&it);
    rhashtable_walk_exit(&it);
    rhashtable_free_and_destroy(&hts[8], free_obj_cb, NULL);
    run_rcu_callbacks();
}

static void phase_collision_max_restart(void)
{
    printf("PHASE_collision_elasticity=1\n");
    reset_async_model();
    struct rhashtable_params_h p;
    base_params(&p);
    p.key_len = 0;
    p.obj_hashfn = custom_const_hash;
    p.obj_cmpfn = custom_obj_cmp;
    int rc = init_plain(&hts[9], &p);
    printf("collision_init_rc=%d\n", rc);
    for (unsigned int i = 550; i < 590; i++) {
        void *ret = rhashtable_insert_slow(&hts[9], &objs[i].key, &objs[i].rh.rhead);
        if (i == 565 || i == 566 || i == 582 || i == 583 || i == 589)
            print_ptr_result("collision_insert", ret);
    }
    print_ht_state("collision_unmigrated", &hts[9]);
    flush_async();
    print_ht_state("collision_after_flush", &hts[9]);
    print_ptr_result("collision_postflush_insert", rhashtable_insert_slow(&hts[9], &objs[582].key, &objs[582].rh.rhead));
    flush_async();
    print_ht_state("collision_postflush", &hts[9]);
    rhashtable_destroy(&hts[9]);
    run_rcu_callbacks();

    printf("PHASE_max_size_cap=1\n");
    reset_async_model();
    base_params(&p);
    p.nelem_hint = 1;
    p.min_size = 4;
    p.max_size = 4;
    rc = init_plain(&hts[9], &p);
    printf("maxcap_init_rc=%d\n", rc);
    for (unsigned int i = 570; i < 578; i++)
        rhashtable_insert_slow(&hts[9], NULL, &objs[i].rh.rhead);
    print_ht_state("maxcap_before_e2big", &hts[9]);
    print_ptr_result("maxcap_insert_result", rhashtable_insert_slow(&hts[9], NULL, &objs[578].rh.rhead));
    flush_async();
    print_ht_state("maxcap_final", &hts[9]);
    rhashtable_destroy(&hts[9]);
    run_rcu_callbacks();

    printf("PHASE_walk_restart_validation=1\n");
    reset_async_model();
    base_params(&p);
    p.nelem_hint = 8;
    rc = init_plain(&hts[9], &p);
    printf("wrv_init_rc=%d\n", rc);
    for (unsigned int i = 580; i < 584; i++)
        rhashtable_insert_slow(&hts[9], NULL, &objs[i].rh.rhead);
    struct rhashtable_iter_h it;
    memset(&it, 0xa5, sizeof(it));
    rhashtable_walk_enter(&hts[9], &it);
    printf("wrv_start0=%d\n", rhashtable_walk_start_check(&it));
    print_ptr_result("wrv_first", rhashtable_walk_next(&it));
    rhashtable_walk_stop(&it);
    printf("wrv_start1=%d\n", rhashtable_walk_start_check(&it));
    print_iter("wrv_validated", &it);
    print_ptr_result("wrv_second", rhashtable_walk_next(&it));
    print_iter("wrv_after_second", &it);
    rhashtable_walk_stop(&it);
    rhashtable_walk_exit(&it);
    rhashtable_destroy(&hts[9]);
    run_rcu_callbacks();
}

static void phase_cancel_destroy_future(void)
{
    printf("PHASE_cancel_destroy_future=1\n");
    reset_async_model();
    struct rhashtable_params_h p;
    base_params(&p);
    p.nelem_hint = 1;
    p.min_size = 4;
    p.insecure_elasticity = false;
    int rc = init_plain(&hts[6], &p);
    printf("cancel_init_rc=%d\n", rc);
    for (unsigned int i = 0; i < 6; i++)
        rhashtable_insert_slow(&hts[6], NULL, &objs[i].rh.rhead);
    print_ht_state("cancel_future_unmigrated", &hts[6]);
    /* irq_work_sync inside destroy runs the irq bounce, after which cancel
     * removes the queued process worker.  Both current and future tables must
     * still be torn down in order. */
    printf("cancel_free_begin=1\n");
    rhashtable_free_and_destroy(&hts[6], free_obj_cb, NULL);
    printf("cancel_free_end=1\n");
    run_rcu_callbacks();
}

static void phase_direct_nested_exports(void)
{
    printf("PHASE_direct_nested_exports=1\n");
    /* Fabricate the upstream fixed nested header and validate address/page
     * allocation composition for representative hashes. */
    size_t bytes = 72;
    struct bucket_table_h *tbl = tracked_alloc(9, bytes, GFP_ATOMIC_U | GFP_ZERO_U, 98);
    tbl->size = 2048;
    tbl->nest = 2;
    tbl->hash_rnd = 0xabcdef01U;
    unsigned long *top = (unsigned long *)tracked_alloc(10, 4096, GFP_ATOMIC_U | GFP_ZERO_U, 97);
    *(unsigned long **)((char *)tbl + 64) = top;
    for (unsigned int i = 0; i < 8; i++) {
        unsigned int hash = (i * 173 + 5) & 2047;
        void **cell = rht_bucket_nested_insert(&hts[7], tbl, hash);
        printf("nested_insert_cell_%u=%s\n", i, canon_ptr(cell));
        void **same = rht_bucket_nested(tbl, hash);
        printf("nested_lookup_cell_%u=%s same=%u\n", i, canon_ptr(same), same == cell);
    }
    printf("nested_probe_1999=%s\n", canon_ptr(__rht_bucket_nested(tbl, 1999)));
    bucket_table_free(tbl);
}

int main(void)
{
    setvbuf(stdout, NULL, _IONBF, 0);
    init_environment();
    register_static_names();
    printf("HARNESS_BEGIN rhashtable=1\n");
    printf("preempt_initial=0x%lx\n", *(unsigned long *)(harness_percpu_area + PC_PREEMPT_COUNT));

    phase_hash_vectors();
    phase_init_matrix();
    phase_basic_insert_next();
    phase_walk_regular();
    phase_future_insert_failure();
    phase_rhlist();
    phase_walk_resize_rcu();
    phase_nested_growth();
    phase_shrink_automatic();
    phase_walk_resize_eagain();
    phase_collision_max_restart();
    phase_cancel_destroy_future();
    phase_direct_nested_exports();

    printf("preempt_final=0x%lx\n", *(unsigned long *)(harness_percpu_area + PC_PREEMPT_COUNT));
    printf("async_left work=%u irq=%u rcu=%u\n", workq_len, irqw_len, rcuq_len);
    unsigned int live = 0;
    for (unsigned int i = 0; i < alloc_count; i++)
        if (!allocs[i].freed)
            live++;
    printf("alloc_records=%u live=%u\n", alloc_count, live);
    dump_counters("final");
    printf("HARNESS_END checks=complete\n");
    return harness_failures ? 1 : 0;
}
