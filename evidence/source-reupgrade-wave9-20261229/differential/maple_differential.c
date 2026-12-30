// SPDX-License-Identifier: GPL-2.0
/* Host differential harness for Linux lib/maple_tree.c oracle vs genuine Rust.
 * Validation-only; not part of the kernel build.  Both objects execute their
 * exact machine code against the same modeled extern execution environment.
 */
#define _GNU_SOURCE
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>
#include <stdarg.h>
#include <limits.h>
#include <time.h>

typedef uint32_t gfp_t;

struct maple_tree {
    uint32_t ma_lock;
    uint32_t ma_flags;
    void *ma_root;
};

struct ma_state {
    struct maple_tree *tree;
    unsigned long index;
    unsigned long last;
    void *node;
    unsigned long min;
    unsigned long max;
    void *sheaf;
    void *alloc;
    unsigned long node_request;
    uint32_t status;
    unsigned char depth;
    unsigned char offset;
    unsigned char mas_flags;
    unsigned char end;
    uint32_t store_type;
};

_Static_assert(sizeof(struct maple_tree) == 16, "maple_tree size");
_Static_assert(offsetof(struct maple_tree, ma_root) == 8, "ma_root offset");
_Static_assert(sizeof(struct ma_state) == 88, "ma_state size");
_Static_assert(offsetof(struct ma_state, node) == 24, "mas node offset");
_Static_assert(offsetof(struct ma_state, sheaf) == 48, "mas sheaf offset");
_Static_assert(offsetof(struct ma_state, status) == 72, "mas status offset");
_Static_assert(offsetof(struct ma_state, store_type) == 80, "mas store offset");

#define MT_FLAGS_ALLOC_RANGE 0x01U
#define MT_FLAGS_USE_RCU 0x02U
#define MT_FLAGS_HEIGHT_MASK 0x7cU
#define MT_FLAGS_LOCK_EXTERN 0x300U
#define MT_FLAGS_ALLOC_WRAPPED 0x0800U
#define MA_START 1U
#define GFP_KERNEL 3264U
#define GFP_NOWAIT 10240U
#define GFP_ATOMIC 2080U
#define __GFP_NOFAIL (1U << 15)
#define ENOMEM 12
#define EBUSY 16
#define EINVAL 22

enum {
    EV_LOCK = 1,
    EV_UNLOCK,
    EV_ALLOC_ONE,
    EV_KFREE,
    EV_CREATE_CACHE,
    EV_FREE_BULK,
    EV_PREFILL,
    EV_REFILL,
    EV_RETURN_SHEAF,
    EV_ALLOC_SHEAF,
    EV_CALL_RCU,
    EV_KVFREE_RCU,
    EV_PREEMPT_THUNK,
};

struct event {
    uint32_t kind;
    uint64_t a, b, c, d;
};

#define MAX_EVENTS 1048576
static struct event events[2][MAX_EVENTS];
static size_t nevents[2];
static int event_overflow[2];
static unsigned long long event_kind_counts[2][24];
static int cur_side;
static unsigned long alloc_seq;
static unsigned long alloc_fail_at;
static int alloc_fail_mode; /* 0 never, 1 once, 2 always */

static char outbuf[2][8388608];
static size_t outlen[2];
static int out_overflow[2];
static unsigned long long observation_count;
static bool events_enabled = true;

static void event_log(uint32_t kind, uint64_t a, uint64_t b, uint64_t c, uint64_t d)
{
    size_t n;
    if (!events_enabled)
        return;
    n = nevents[cur_side];
    if (n < MAX_EVENTS) {
        events[cur_side][n].kind = kind;
        events[cur_side][n].a = a;
        events[cur_side][n].b = b;
        events[cur_side][n].c = c;
        events[cur_side][n].d = d;
    } else {
        event_overflow[cur_side] = 1;
    }
    nevents[cur_side]++;
    if (kind < 24)
        event_kind_counts[cur_side][kind]++;
}

static void outf(const char *fmt, ...)
{
    va_list ap;
    int n;
    if (out_overflow[cur_side])
        return;
    va_start(ap, fmt);
    n = vsnprintf(outbuf[cur_side] + outlen[cur_side],
                  sizeof(outbuf[cur_side]) - outlen[cur_side], fmt, ap);
    va_end(ap);
    if (n < 0 || outlen[cur_side] + (size_t)n >= sizeof(outbuf[cur_side])) {
        out_overflow[cur_side] = 1;
        return;
    }
    outlen[cur_side] += (size_t)n;
    if (cur_side == 0)
        observation_count++;
}

static void reset_side(int side)
{
    nevents[side] = 0;
    event_overflow[side] = 0;
    memset(event_kind_counts[side], 0, sizeof(event_kind_counts[side]));
    outlen[side] = 0;
    out_overflow[side] = 0;
    outbuf[side][0] = 0;
}

/* User x86-64 Linux leaves %gs base at zero; the exact kernel preempt-count
 * instructions in the objects therefore target this host storage.
 */
unsigned long __preempt_count;

void preempt_schedule_model(void)
{
    event_log(EV_PREEMPT_THUNK, __preempt_count, 0, 0, 0);
}

__attribute__((naked)) void preempt_schedule_thunk(void)
{
    __asm__ volatile(
        "pushq %rbp\n\t"
        "movq %rsp, %rbp\n\t"
        "pushq %rdi\n\tpushq %rsi\n\tpushq %rdx\n\tpushq %rcx\n\tpushq %rax\n\t"
        "pushq %r8\n\tpushq %r9\n\tpushq %r10\n\tpushq %r11\n\t"
        "call preempt_schedule_model\n\t"
        "popq %r11\n\tpopq %r10\n\tpopq %r9\n\tpopq %r8\n\tpopq %rax\n\t"
        "popq %rcx\n\tpopq %rdx\n\tpopq %rsi\n\tpopq %rdi\n\tpopq %rbp\n\t"
        "ret\n\t");
}

void _raw_spin_lock(void *lock) { event_log(EV_LOCK, 0, 0, 0, 0); (void)lock; }
void _raw_spin_unlock(void *lock) { event_log(EV_UNLOCK, 0, 0, 0, 0); (void)lock; }

struct kmem_cache {
    unsigned int object_size;
    unsigned int align;
    unsigned int sheaf_capacity;
    unsigned int ordinal;
};

struct slab_sheaf {
    struct kmem_cache *cache;
    unsigned int capacity;
    unsigned int size;
    void **objects;
};

struct kmem_cache_args {
    unsigned int align;
    unsigned int useroffset;
    unsigned int usersize;
    unsigned int freeptr_offset;
    bool use_freeptr_offset;
    void (*ctor)(void *);
    unsigned int sheaf_capacity;
};

static unsigned int cache_seq;

struct kmem_cache *__kmem_cache_create_args(const char *name, unsigned int object_size,
        struct kmem_cache_args *args, unsigned int flags)
{
    struct kmem_cache *cache = calloc(1, sizeof(*cache));
    if (!cache) {
        fprintf(stderr, "host cache calloc failed\n");
        exit(2);
    }
    cache->object_size = object_size;
    cache->align = args ? args->align : 0;
    cache->sheaf_capacity = args ? args->sheaf_capacity : 0;
    cache->ordinal = ++cache_seq;
    event_log(EV_CREATE_CACHE, object_size, cache->align, cache->sheaf_capacity, flags);
    (void)name;
    return cache;
}

static bool allocation_should_fail(unsigned long seq)
{
    if (alloc_fail_mode == 2)
        return true;
    if (alloc_fail_mode == 1 && seq == alloc_fail_at) {
        /* A failed object ordinal is not allocated, so consume the injection
         * explicitly; otherwise the same retry would fail forever.
         */
        alloc_fail_mode = 0;
        return true;
    }
    return false;
}

static void *cache_alloc_object(struct kmem_cache *cache, bool zero)
{
    void *p = NULL;
    size_t size = cache ? cache->object_size : 256;
    size_t align = cache && cache->align ? cache->align : 256;
    if (posix_memalign(&p, align, size)) {
        fprintf(stderr, "host posix_memalign failed\n");
        exit(2);
    }
    if (zero)
        memset(p, 0, size);
    alloc_seq++;
    return p;
}

void *kmem_cache_alloc_noprof(struct kmem_cache *cache, gfp_t gfp)
{
    unsigned long seq = alloc_seq + 1;
    bool fail = allocation_should_fail(seq);
    event_log(EV_ALLOC_ONE, seq, gfp, fail ? 0 : 1, cache ? cache->object_size : 0);
    if (fail)
        return NULL;
    return cache_alloc_object(cache, true);
}

void kfree(const void *ptr)
{
    event_log(EV_KFREE, ptr != NULL, 0, 0, 0);
    free((void *)ptr);
}

void kmem_cache_free_bulk(struct kmem_cache *cache, size_t size, void **list)
{
    size_t i;
    event_log(EV_FREE_BULK, size, 0, 0, 0);
    for (i = 0; i < size; i++)
        free(list[i]);
    (void)cache;
}

struct slab_sheaf *kmem_cache_prefill_sheaf(struct kmem_cache *cache, gfp_t gfp, unsigned int size)
{
    struct slab_sheaf *sheaf;
    unsigned int i;
    unsigned int capacity = size;
    event_log(EV_PREFILL, gfp, size, cache ? cache->sheaf_capacity : 0, 0);
    if (!size)
        return NULL;
    if (allocation_should_fail(alloc_seq + 1))
        return NULL;
    sheaf = calloc(1, sizeof(*sheaf));
    if (!sheaf) {
        fprintf(stderr, "host sheaf calloc failed\n");
        exit(2);
    }
    if (cache && capacity < cache->sheaf_capacity)
        capacity = cache->sheaf_capacity;
    sheaf->objects = calloc(capacity, sizeof(void *));
    if (!sheaf->objects) {
        fprintf(stderr, "host sheaf objects calloc failed\n");
        exit(2);
    }
    sheaf->cache = cache;
    sheaf->capacity = capacity;
    for (i = 0; i < size; i++)
        sheaf->objects[i] = cache_alloc_object(cache, true);
    sheaf->size = size;
    return sheaf;
}

void *kmem_cache_alloc_from_sheaf_noprof(struct kmem_cache *cache, gfp_t gfp, struct slab_sheaf *sheaf)
{
    void *ret = NULL;
    if (sheaf && sheaf->size)
        ret = sheaf->objects[--sheaf->size];
    event_log(EV_ALLOC_SHEAF, gfp, ret != NULL, sheaf ? sheaf->size : 0, 0);
    (void)cache;
    return ret;
}

int kmem_cache_refill_sheaf(struct kmem_cache *cache, gfp_t gfp,
        struct slab_sheaf **sheafp, unsigned int size)
{
    struct slab_sheaf *sheaf = *sheafp;
    event_log(EV_REFILL, gfp, size, sheaf ? sheaf->size : 0, sheaf ? sheaf->capacity : 0);
    if (!sheaf)
        return -EINVAL;
    if (sheaf->size >= size)
        return 0;
    if (allocation_should_fail(alloc_seq + 1))
        return -ENOMEM;
    while (sheaf->size < size && sheaf->size < sheaf->capacity) {
        sheaf->objects[sheaf->size] = cache_alloc_object(cache, true);
        sheaf->size++;
    }
    if (sheaf->size < size) {
        struct slab_sheaf *replacement = kmem_cache_prefill_sheaf(cache, gfp, size);
        unsigned int i;
        if (!replacement)
            return -ENOMEM;
        for (i = 0; i < sheaf->size; i++)
            free(sheaf->objects[i]);
        free(sheaf->objects);
        free(sheaf);
        *sheafp = replacement;
    }
    return 0;
}

void kmem_cache_return_sheaf(struct kmem_cache *cache, gfp_t gfp, struct slab_sheaf *sheaf)
{
    unsigned int i;
    event_log(EV_RETURN_SHEAF, gfp, sheaf ? sheaf->size : 0, sheaf ? sheaf->capacity : 0, 0);
    if (!sheaf)
        return;
    for (i = 0; i < sheaf->size; i++)
        free(sheaf->objects[i]);
    free(sheaf->objects);
    free(sheaf);
    (void)cache;
}

unsigned int kmem_cache_sheaf_size(struct slab_sheaf *sheaf)
{
    return sheaf ? sheaf->size : 0;
}

struct callback_head {
    struct callback_head *next;
    void (*func)(struct callback_head *head);
};

void call_rcu(struct callback_head *head, void (*func)(struct callback_head *head))
{
    event_log(EV_CALL_RCU, 0, 0, 0, 0);
    func(head);
}

void kvfree_call_rcu(void *head, void *ptr)
{
    event_log(EV_KVFREE_RCU, ptr != NULL, 0, 0, 0);
    free(ptr);
    (void)head;
}

/* ------------------------------------------------------------------------
 * Public API declarations.  Oracle symbols are renamed by the runner.
 * --------------------------------------------------------------------- */

#define DECLARE_MAPLE_API(P) \
    void P##maple_tree_init(void); \
    void *P##mtree_load(struct maple_tree *, unsigned long); \
    int P##mtree_insert(struct maple_tree *, unsigned long, void *, gfp_t); \
    int P##mtree_insert_range(struct maple_tree *, unsigned long, unsigned long, void *, gfp_t); \
    int P##mtree_alloc_range(struct maple_tree *, unsigned long *, void *, unsigned long, unsigned long, unsigned long, gfp_t); \
    int P##mtree_alloc_cyclic(struct maple_tree *, unsigned long *, void *, unsigned long, unsigned long, unsigned long *, gfp_t); \
    int P##mtree_alloc_rrange(struct maple_tree *, unsigned long *, void *, unsigned long, unsigned long, unsigned long, gfp_t); \
    int P##mtree_store_range(struct maple_tree *, unsigned long, unsigned long, void *, gfp_t); \
    int P##mtree_store(struct maple_tree *, unsigned long, void *, gfp_t); \
    void *P##mtree_erase(struct maple_tree *, unsigned long); \
    int P##mtree_dup(struct maple_tree *, struct maple_tree *, gfp_t); \
    int P##__mt_dup(struct maple_tree *, struct maple_tree *, gfp_t); \
    void P##mtree_destroy(struct maple_tree *); \
    void P##__mt_destroy(struct maple_tree *); \
    void *P##mas_walk(struct ma_state *); \
    void *P##mas_store(struct ma_state *, void *); \
    void *P##mas_erase(struct ma_state *); \
    int P##mas_store_gfp(struct ma_state *, void *, gfp_t); \
    void P##mas_store_prealloc(struct ma_state *, void *); \
    void *P##mas_find(struct ma_state *, unsigned long); \
    void *P##mas_find_range(struct ma_state *, unsigned long); \
    void *P##mas_find_rev(struct ma_state *, unsigned long); \
    void *P##mas_find_range_rev(struct ma_state *, unsigned long); \
    int P##mas_preallocate(struct ma_state *, void *, gfp_t); \
    int P##mas_alloc_cyclic(struct ma_state *, unsigned long *, void *, unsigned long, unsigned long, unsigned long *, gfp_t); \
    bool P##mas_nomem(struct ma_state *, gfp_t); \
    bool P##mas_nomem_nofail(struct ma_state *, unsigned long, unsigned long); \
    void P##mas_pause(struct ma_state *); \
    void P##mas_destroy(struct ma_state *); \
    void *P##mas_prev(struct ma_state *, unsigned long); \
    void *P##mas_prev_range(struct ma_state *, unsigned long); \
    void *P##mas_next(struct ma_state *, unsigned long); \
    void *P##mas_next_range(struct ma_state *, unsigned long); \
    int P##mas_empty_area(struct ma_state *, unsigned long, unsigned long, unsigned long); \
    int P##mas_empty_area_rev(struct ma_state *, unsigned long, unsigned long, unsigned long); \
    void *P##mt_find(struct maple_tree *, unsigned long *, unsigned long); \
    void *P##mt_find_after(struct maple_tree *, unsigned long *, unsigned long); \
    void *P##mt_prev(struct maple_tree *, unsigned long, unsigned long); \
    void *P##mt_next(struct maple_tree *, unsigned long, unsigned long)

DECLARE_MAPLE_API();
DECLARE_MAPLE_API(oracle_);

struct maple_api {
    void (*maple_tree_init)(void);
    void *(*mtree_load)(struct maple_tree *, unsigned long);
    int (*mtree_insert)(struct maple_tree *, unsigned long, void *, gfp_t);
    int (*mtree_insert_range)(struct maple_tree *, unsigned long, unsigned long, void *, gfp_t);
    int (*mtree_alloc_range)(struct maple_tree *, unsigned long *, void *, unsigned long, unsigned long, unsigned long, gfp_t);
    int (*mtree_alloc_cyclic)(struct maple_tree *, unsigned long *, void *, unsigned long, unsigned long, unsigned long *, gfp_t);
    int (*mtree_alloc_rrange)(struct maple_tree *, unsigned long *, void *, unsigned long, unsigned long, unsigned long, gfp_t);
    int (*mtree_store_range)(struct maple_tree *, unsigned long, unsigned long, void *, gfp_t);
    int (*mtree_store)(struct maple_tree *, unsigned long, void *, gfp_t);
    void *(*mtree_erase)(struct maple_tree *, unsigned long);
    int (*mtree_dup)(struct maple_tree *, struct maple_tree *, gfp_t);
    int (*__mt_dup)(struct maple_tree *, struct maple_tree *, gfp_t);
    void (*mtree_destroy)(struct maple_tree *);
    void (*__mt_destroy)(struct maple_tree *);
    void *(*mas_walk)(struct ma_state *);
    void *(*mas_store)(struct ma_state *, void *);
    void *(*mas_erase)(struct ma_state *);
    int (*mas_store_gfp)(struct ma_state *, void *, gfp_t);
    void (*mas_store_prealloc)(struct ma_state *, void *);
    void *(*mas_find)(struct ma_state *, unsigned long);
    void *(*mas_find_range)(struct ma_state *, unsigned long);
    void *(*mas_find_rev)(struct ma_state *, unsigned long);
    void *(*mas_find_range_rev)(struct ma_state *, unsigned long);
    int (*mas_preallocate)(struct ma_state *, void *, gfp_t);
    int (*mas_alloc_cyclic)(struct ma_state *, unsigned long *, void *, unsigned long, unsigned long, unsigned long *, gfp_t);
    bool (*mas_nomem)(struct ma_state *, gfp_t);
    bool (*mas_nomem_nofail)(struct ma_state *, unsigned long, unsigned long);
    void (*mas_pause)(struct ma_state *);
    void (*mas_destroy)(struct ma_state *);
    void *(*mas_prev)(struct ma_state *, unsigned long);
    void *(*mas_prev_range)(struct ma_state *, unsigned long);
    void *(*mas_next)(struct ma_state *, unsigned long);
    void *(*mas_next_range)(struct ma_state *, unsigned long);
    int (*mas_empty_area)(struct ma_state *, unsigned long, unsigned long, unsigned long);
    int (*mas_empty_area_rev)(struct ma_state *, unsigned long, unsigned long, unsigned long);
    void *(*mt_find)(struct maple_tree *, unsigned long *, unsigned long);
    void *(*mt_find_after)(struct maple_tree *, unsigned long *, unsigned long);
    void *(*mt_prev)(struct maple_tree *, unsigned long, unsigned long);
    void *(*mt_next)(struct maple_tree *, unsigned long, unsigned long);
};

#define INIT_MAPLE_API(P) { \
    .maple_tree_init = P##maple_tree_init, \
    .mtree_load = P##mtree_load, .mtree_insert = P##mtree_insert, \
    .mtree_insert_range = P##mtree_insert_range, .mtree_alloc_range = P##mtree_alloc_range, \
    .mtree_alloc_cyclic = P##mtree_alloc_cyclic, .mtree_alloc_rrange = P##mtree_alloc_rrange, \
    .mtree_store_range = P##mtree_store_range, .mtree_store = P##mtree_store, \
    .mtree_erase = P##mtree_erase, .mtree_dup = P##mtree_dup, .__mt_dup = P##__mt_dup, \
    .mtree_destroy = P##mtree_destroy, .__mt_destroy = P##__mt_destroy, \
    .mas_walk = P##mas_walk, .mas_store = P##mas_store, .mas_erase = P##mas_erase, \
    .mas_store_gfp = P##mas_store_gfp, .mas_store_prealloc = P##mas_store_prealloc, \
    .mas_find = P##mas_find, .mas_find_range = P##mas_find_range, \
    .mas_find_rev = P##mas_find_rev, .mas_find_range_rev = P##mas_find_range_rev, \
    .mas_preallocate = P##mas_preallocate, .mas_alloc_cyclic = P##mas_alloc_cyclic, \
    .mas_nomem = P##mas_nomem, .mas_nomem_nofail = P##mas_nomem_nofail, \
    .mas_pause = P##mas_pause, .mas_destroy = P##mas_destroy, \
    .mas_prev = P##mas_prev, .mas_prev_range = P##mas_prev_range, \
    .mas_next = P##mas_next, .mas_next_range = P##mas_next_range, \
    .mas_empty_area = P##mas_empty_area, .mas_empty_area_rev = P##mas_empty_area_rev, \
    .mt_find = P##mt_find, .mt_find_after = P##mt_find_after, \
    .mt_prev = P##mt_prev, .mt_next = P##mt_next, \
}

static struct maple_api rust_api = INIT_MAPLE_API();
static struct maple_api oracle_api = INIT_MAPLE_API(oracle_);

/* ------------------------------------------------------------------------
 * Scenario helpers.
 * --------------------------------------------------------------------- */

static void mt_init_local(struct maple_tree *mt, unsigned int flags)
{
    memset(mt, 0, sizeof(*mt));
    mt->ma_flags = flags;
}

static struct ma_state mas_init(struct maple_tree *mt, unsigned long first, unsigned long last)
{
    struct ma_state mas;
    memset(&mas, 0, sizeof(mas));
    mas.tree = mt;
    mas.index = first;
    mas.last = last;
    mas.status = MA_START;
    mas.max = ULONG_MAX;
    return mas;
}

static void *fake_ptr(unsigned long n)
{
    return (void *)(0x200000UL + (n << 4));
}

static void print_ptr_result(const char *op, unsigned long index, const void *ret)
{
    outf("%s(%lu)=%lx\n", op, index, (unsigned long)ret);
}

static void dump_mas(const char *tag, struct ma_state *mas, const void *ret)
{
    outf("%s ret=%lx index=%lu last=%lu status=%u depth=%u offset=%u end=%u min=%lu max=%lu req=%lu sheaf=%u alloc=%u\n",
         tag, (unsigned long)ret, mas->index, mas->last, mas->status, mas->depth,
         mas->offset, mas->end, mas->min, mas->max, mas->node_request,
         mas->sheaf != NULL, mas->alloc != NULL);
}

static void probe_loads(struct maple_api *a, struct maple_tree *mt,
                        const unsigned long *indices, size_t n)
{
    size_t i;
    for (i = 0; i < n; i++)
        outf("load %lu=%lx\n", indices[i], (unsigned long)a->mtree_load(mt, indices[i]));
}

static void scenario_basic(struct maple_api *a)
{
    static const unsigned long idxs[] = {
        0, 1, 2, 3, 7, 8, 15, 16, 31, 32, 63, 64, 65,
        127, 128, 255, 256, 4095, 4096, 4097, 65535, 65536,
        (1UL << 24), ULONG_MAX - 1, ULONG_MAX
    };
    struct maple_tree mt;
    size_t i;

    mt_init_local(&mt, 0);
    outf("basic begin\n");
    for (i = 0; i < sizeof(idxs) / sizeof(idxs[0]); i++) {
        int ret = a->mtree_store(&mt, idxs[i], fake_ptr(i + 1), GFP_KERNEL);
        outf("store %lu ret=%d flags=%x\n", idxs[i], ret, mt.ma_flags);
    }
    probe_loads(a, &mt, idxs, sizeof(idxs) / sizeof(idxs[0]));
    for (i = 0; i < 10; i++) {
        void *ret = a->mtree_erase(&mt, idxs[i]);
        print_ptr_result("erase", idxs[i], ret);
        outf("posterase %lu=%lx\n", idxs[i], (unsigned long)a->mtree_load(&mt, idxs[i]));
    }
    outf("insert new=%d\n", a->mtree_insert(&mt, 777, fake_ptr(77), GFP_KERNEL));
    outf("insert busy=%d\n", a->mtree_insert(&mt, 777, fake_ptr(78), GFP_KERNEL));
    outf("insert range=%d\n", a->mtree_insert_range(&mt, 900, 920, fake_ptr(90), GFP_KERNEL));
    outf("insert range busy=%d\n", a->mtree_insert_range(&mt, 910, 930, fake_ptr(91), GFP_KERNEL));
    probe_loads(a, &mt, (const unsigned long[]){776,777,778,899,900,915,920,921,930}, 9);
    a->mtree_destroy(&mt);
    outf("basic end rootnull=%u flags=%x\n", mt.ma_root == NULL, mt.ma_flags);
}

static void scenario_ranges(struct maple_api *a)
{
    struct maple_tree mt;
    size_t i;
    static const struct { unsigned long first, last, ptr; } ranges[] = {
        { 10, 19, 1 }, { 30, 30, 2 }, { 40, 70, 3 }, { 80, 75, 4 },
        { 100, 200, 5 }, { 150, 159, 6 }, { 160, 169, 7 },
        { 170, 179, 8 }, { 180, 190, 9 }, { 300, 500, 10 },
        { 250, 350, 11 }, { 450, 550, 12 }, { 0, 0, 13 },
        { ULONG_MAX - 3, ULONG_MAX, 14 },
    };

    mt_init_local(&mt, 0);
    outf("ranges begin\n");
    for (i = 0; i < sizeof(ranges) / sizeof(ranges[0]); i++) {
        int ret = a->mtree_store_range(&mt, ranges[i].first, ranges[i].last,
                                       fake_ptr(ranges[i].ptr), GFP_KERNEL);
        outf("store_range %lu-%lu ret=%d\n", ranges[i].first, ranges[i].last, ret);
    }
    for (i = 0; i < 620; i += 17)
        outf("rload %lu=%lx\n", i, (unsigned long)a->mtree_load(&mt, i));
    outf("rload max=%lx\n", (unsigned long)a->mtree_load(&mt, ULONG_MAX));
    for (i = 0; i < sizeof(ranges) / sizeof(ranges[0]); i += 2) {
        void *ret = a->mtree_erase(&mt, ranges[i].first);
        print_ptr_result("rerase", ranges[i].first, ret);
    }
    a->mtree_destroy(&mt);
    outf("ranges end rootnull=%u\n", mt.ma_root == NULL);
}

static void scenario_iteration(struct maple_api *a)
{
    struct maple_tree mt;
    unsigned long idx;
    void *ret;
    struct ma_state mas;
    size_t i;
    static const unsigned long vals[] = {
        0, 2, 5, 16, 17, 31, 33, 64, 100, 128, 129, 1000, 4096, 10000, ULONG_MAX
    };

    mt_init_local(&mt, 0);
    outf("iter begin\n");
    for (i = 0; i < sizeof(vals) / sizeof(vals[0]); i++)
        a->mtree_store(&mt, vals[i], fake_ptr(i + 100), GFP_KERNEL);
    idx = 0;
    while ((ret = a->mt_find(&mt, &idx, ULONG_MAX)) != NULL) {
        outf("find next=%lu ret=%lx\n", idx, (unsigned long)ret);
        /* ULONG_MAX + 1 wraps to zero; that is the end of the forward scan. */
        if (idx == 0)
            break;
    }
    outf("find end idx=%lu ret=%lx\n", idx, (unsigned long)ret);
    idx = 1;
    while ((ret = a->mt_find_after(&mt, &idx, ULONG_MAX)) != NULL) {
        outf("findafter next=%lu ret=%lx\n", idx, (unsigned long)ret);
        if (idx == 0)
            break;
    }
    {
        static const unsigned long next_inputs[] = {
            0, 1, 2, 3, 5, 6, 16, 17, 32, 63, 64, 100, 127, 128,
            999, 1000, 4095, 4096, 9999, 10000, ULONG_MAX - 1, ULONG_MAX
        };
        for (i = 0; i < sizeof(next_inputs) / sizeof(next_inputs[0]); i++) {
            idx = next_inputs[i];
            ret = a->mt_next(&mt, idx, ULONG_MAX);
            outf("next from=%lu ret=%lx\n", idx, (unsigned long)ret);
        }
        static const unsigned long prev_inputs[] = {
            ULONG_MAX, ULONG_MAX - 1, 10001, 10000, 9999, 4097, 4096,
            1001, 1000, 129, 128, 100, 64, 33, 32, 17, 16, 5, 2, 1, 0
        };
        for (i = 0; i < sizeof(prev_inputs) / sizeof(prev_inputs[0]); i++) {
            idx = prev_inputs[i];
            ret = a->mt_prev(&mt, idx, 0);
            outf("prev from=%lu ret=%lx\n", idx, (unsigned long)ret);
        }
    }

    mas = mas_init(&mt, 0, 0);
    while ((ret = a->mas_find(&mas, ULONG_MAX)) != NULL) {
        dump_mas("mas_find", &mas, ret);
        if (mas.index == ULONG_MAX)
            break;
    }
    dump_mas("mas_find_end", &mas, ret);
    mas = mas_init(&mt, ULONG_MAX, ULONG_MAX);
    while ((ret = a->mas_find_rev(&mas, 0)) != NULL) {
        dump_mas("mas_find_rev", &mas, ret);
        if (mas.index == 0)
            break;
    }
    dump_mas("mas_find_rev_end", &mas, ret);

    mas = mas_init(&mt, 0, 0);
    while ((ret = a->mas_next(&mas, ULONG_MAX)) != NULL)
        dump_mas("mas_next", &mas, ret);
    dump_mas("mas_next_end", &mas, ret);
    mas = mas_init(&mt, ULONG_MAX, ULONG_MAX);
    while ((ret = a->mas_prev(&mas, 0)) != NULL)
        dump_mas("mas_prev", &mas, ret);
    dump_mas("mas_prev_end", &mas, ret);
    a->mtree_destroy(&mt);
    outf("iter end\n");
}

static void scenario_alloc_tree(struct maple_api *a)
{
    struct maple_tree mt;
    unsigned long start, next;
    int ret;
    size_t i;
    static const struct { unsigned long size, min, max; } reqs[] = {
        {1, 0, ULONG_MAX}, {4, 0, ULONG_MAX}, {16, 100, 1000},
        {8, 100, 1000}, {32, 0, ULONG_MAX}, {1, 0, 20},
        {64, 1000, 5000}, {128, 0, ULONG_MAX},
    };

    mt_init_local(&mt, MT_FLAGS_ALLOC_RANGE);
    outf("alloc begin\n");
    for (i = 0; i < sizeof(reqs) / sizeof(reqs[0]); i++) {
        start = 0;
        ret = a->mtree_alloc_range(&mt, &start, fake_ptr(i + 200), reqs[i].size,
                                   reqs[i].min, reqs[i].max, GFP_KERNEL);
        outf("alloc_range size=%lu min=%lu max=%lu ret=%d start=%lu\n",
             reqs[i].size, reqs[i].min, reqs[i].max, ret, start);
    }
    for (i = 0; i < 8; i++) {
        start = 0;
        ret = a->mtree_alloc_rrange(&mt, &start, fake_ptr(i + 220), 4 + i * 3,
                                    0, 2000, GFP_KERNEL);
        outf("alloc_rrange %lu ret=%d start=%lu\n", 4 + i * 3, ret, start);
    }
    start = 0;
    next = 0;
    for (i = 0; i < 16; i++) {
        ret = a->mtree_alloc_cyclic(&mt, &start, fake_ptr(i + 240), 0, 255, &next, GFP_KERNEL);
        outf("alloc_cyclic %lu ret=%d start=%lu next=%lu\n", i, ret, start, next);
    }
    /* Reverse and forward empty-area advanced searches around occupied holes. */
    {
        struct ma_state mas = mas_init(&mt, 0, 0);
        ret = a->mas_empty_area(&mas, 0, 3000, 25);
        dump_mas("empty_area", &mas, NULL);
        outf("empty_area ret=%d\n", ret);
        mas = mas_init(&mt, 3000, 3000);
        ret = a->mas_empty_area_rev(&mas, 0, 3000, 25);
        dump_mas("empty_area_rev", &mas, NULL);
        outf("empty_area_rev ret=%d\n", ret);
    }
    a->mtree_destroy(&mt);
    outf("alloc end wrappedflag=%u\n", !!(mt.ma_flags & MT_FLAGS_ALLOC_WRAPPED));
}

static void scenario_advanced_prealloc(struct maple_api *a)
{
    struct maple_tree mt;
    struct ma_state mas;
    int ret;
    void *old;
    size_t i;

    mt_init_local(&mt, 0);
    outf("prealloc begin\n");
    mas = mas_init(&mt, 100, 199);
    ret = a->mas_preallocate(&mas, fake_ptr(300), GFP_KERNEL);
    dump_mas("preallocate", &mas, NULL);
    outf("preallocate ret=%d\n", ret);
    a->mas_store_prealloc(&mas, fake_ptr(300));
    dump_mas("store_prealloc", &mas, NULL);
    a->mas_destroy(&mas);
    outf("load pre=%lx\n", (unsigned long)a->mtree_load(&mt, 150));

    for (i = 0; i < 40; i++) {
        mas = mas_init(&mt, i * 10, i * 10 + 5);
        do {
            ret = a->mas_store_gfp(&mas, fake_ptr(310 + i), GFP_KERNEL);
        } while (a->mas_nomem(&mas, GFP_KERNEL));
        outf("store_gfp %lu ret=%d status=%u\n", i, ret, mas.status);
    }
    mas = mas_init(&mt, 15, 15);
    old = a->mas_store(&mas, fake_ptr(400));
    dump_mas("advanced_store", &mas, old);
    mas = mas_init(&mt, 15, 15);
    old = a->mas_erase(&mas);
    dump_mas("advanced_erase", &mas, old);
    a->mtree_destroy(&mt);
    outf("prealloc end\n");
}

static void scenario_duplication_rcu(struct maple_api *a, bool use_rcu)
{
    struct maple_tree mt, dup;
    size_t i;
    int ret;

    mt_init_local(&mt, use_rcu ? MT_FLAGS_USE_RCU : 0);
    mt_init_local(&dup, use_rcu ? MT_FLAGS_USE_RCU : 0);
    outf("dup begin rcu=%u\n", use_rcu);
    for (i = 0; i < 120; i++)
        a->mtree_store_range(&mt, i * 20, i * 20 + (i % 7), fake_ptr(500 + i), GFP_KERNEL);
    ret = a->mtree_dup(&mt, &dup, GFP_KERNEL);
    outf("mtree_dup ret=%d\n", ret);
    for (i = 0; i < 125; i += 13)
        outf("dupload %lu orig=%lx copy=%lx\n", i * 20,
             (unsigned long)a->mtree_load(&mt, i * 20),
             (unsigned long)a->mtree_load(&dup, i * 20));
    a->mtree_destroy(&dup);
    a->mtree_destroy(&mt);
    outf("dup end rootnull=%u%u\n", mt.ma_root == NULL, dup.ma_root == NULL);
}

/* Upstream check_fuzzer() operation extraction.  The helpers deliberately
 * print every API result and the deterministic low byte of ma_root.  Nodes
 * are 256-byte aligned in both implementations, so that byte carries the
 * root/dense/internal encoding without exposing host allocation addresses.
 */
static void fuzz_init(struct maple_tree *mt, int seq)
{
    mt_init_local(mt, 0);
    outf("uf %d init flags=%x\n", seq, mt->ma_flags);
}

static unsigned long fuzz_root_low(const struct maple_tree *mt)
{
    return (unsigned long)mt->ma_root & 0xffUL;
}

static void fuzz_insert(struct maple_api *a, struct maple_tree *mt,
                        unsigned long index, unsigned long ptrbits, int seq)
{
    int ret = a->mtree_insert(mt, index, (void *)(uintptr_t)ptrbits, GFP_KERNEL);
    outf("uf %d insert %lu %lx ret=%d flags=%x rootlow=%lx\n",
         seq, index, ptrbits, ret, mt->ma_flags, fuzz_root_low(mt));
}

static void fuzz_insert_range(struct maple_api *a, struct maple_tree *mt,
                              unsigned long first, unsigned long last,
                              unsigned long ptrbits, int seq)
{
    int ret = a->mtree_insert_range(mt, first, last,
                                    (void *)(uintptr_t)ptrbits, GFP_KERNEL);
    outf("uf %d insert_range %lu %lu %lx ret=%d flags=%x rootlow=%lx\n",
         seq, first, last, ptrbits, ret, mt->ma_flags, fuzz_root_low(mt));
}

static void fuzz_store(struct maple_api *a, struct maple_tree *mt,
                       unsigned long index, unsigned long ptrbits, int seq)
{
    int ret = a->mtree_store(mt, index, (void *)(uintptr_t)ptrbits, GFP_KERNEL);
    outf("uf %d store %lu %lx ret=%d flags=%x rootlow=%lx\n",
         seq, index, ptrbits, ret, mt->ma_flags, fuzz_root_low(mt));
}

static void fuzz_store_range(struct maple_api *a, struct maple_tree *mt,
                             unsigned long first, unsigned long last,
                             unsigned long ptrbits, int seq)
{
    int ret = a->mtree_store_range(mt, first, last,
                                   (void *)(uintptr_t)ptrbits, GFP_KERNEL);
    outf("uf %d store_range %lu %lu %lx ret=%d flags=%x rootlow=%lx\n",
         seq, first, last, ptrbits, ret, mt->ma_flags, fuzz_root_low(mt));
}

static void fuzz_erase(struct maple_api *a, struct maple_tree *mt,
                       unsigned long index, int seq)
{
    void *ret = a->mtree_erase(mt, index);
    outf("uf %d erase %lu ret=%lx flags=%x rootlow=%lx\n",
         seq, index, (unsigned long)ret, mt->ma_flags, fuzz_root_low(mt));
}

static void fuzz_load(struct maple_api *a, struct maple_tree *mt,
                      unsigned long index, int seq)
{
    void *ret = a->mtree_load(mt, index);
    outf("uf %d load %lu ret=%lx flags=%x rootlow=%lx\n",
         seq, index, (unsigned long)ret, mt->ma_flags, fuzz_root_low(mt));
}

static void fuzz_destroy(struct maple_api *a, struct maple_tree *mt, int seq)
{
    a->mtree_destroy(mt);
    outf("uf %d destroy rootnull=%u flags=%x\n", seq, mt->ma_root == NULL,
         mt->ma_flags);
}

static void scenario_upstream_fuzzer(struct maple_api *a)
{
    struct maple_tree mt;

    mt_init_local(&mt, 0);
    outf("upstream fuzzer begin\n");
#include "upstream_fuzzer_ops.inc"
    a->mtree_destroy(&mt);
    outf("upstream fuzzer end finalroot=%u flags=%x\n", mt.ma_root == NULL,
         mt.ma_flags);
}

static void scenario_state_machine(struct maple_api *a)
{
    struct maple_tree mt;
    struct ma_state mas;
    void *ret;
    void *old;
    size_t i;
    static const unsigned long keys[] = {
        0, 2, 3, 5, 8, 13, 21, 34, 55, 89, 144, 233, 377, 610, 987,
        1597, 2584, 4181, 4096, 8192, 65536, ULONG_MAX - 2, ULONG_MAX
    };

    outf("state begin\n");
    mt_init_local(&mt, 0);

    /* Empty-tree none/overflow/underflow edges. */
    mas = mas_init(&mt, 0, 0);
    ret = a->mas_find(&mas, ULONG_MAX);
    dump_mas("state empty find", &mas, ret);
    mas = mas_init(&mt, ULONG_MAX, ULONG_MAX);
    ret = a->mas_find_rev(&mas, 0);
    dump_mas("state empty findrev", &mas, ret);
    mas = mas_init(&mt, 0, 0);
    ret = a->mas_next(&mas, ULONG_MAX);
    dump_mas("state empty next", &mas, ret);
    mas = mas_init(&mt, ULONG_MAX, ULONG_MAX);
    ret = a->mas_prev(&mas, 0);
    dump_mas("state empty prev", &mas, ret);

    /* One-entry dense root at zero, including walk/pause/resume states. */
    outf("state store0=%d\n", a->mtree_store(&mt, 0, fake_ptr(900), GFP_KERNEL));
    mas = mas_init(&mt, 0, 0);
    ret = a->mas_walk(&mas);
    dump_mas("state walk0", &mas, ret);
    a->mas_pause(&mas);
    dump_mas("state pause0", &mas, NULL);
    ret = a->mas_next(&mas, ULONG_MAX);
    dump_mas("state paused next0", &mas, ret);
    ret = a->mtree_erase(&mt, 0);
    outf("state erase0=%lx rootnull=%u\n", (unsigned long)ret, mt.ma_root == NULL);

    /* A populated tree with dense, sparse, chunked, and ULONG_MAX-adjacent keys. */
    for (i = 0; i < sizeof(keys) / sizeof(keys[0]); i++)
        outf("state populate %lu ret=%d\n", keys[i],
             a->mtree_store(&mt, keys[i], fake_ptr(900 + i), GFP_KERNEL));
    outf("state range store=%d\n",
         a->mtree_store_range(&mt, 1000, 1063, fake_ptr(970), GFP_KERNEL));
    outf("state overlap store=%d\n",
         a->mtree_store_range(&mt, 1008, 1031, fake_ptr(971), GFP_KERNEL));

    mas = mas_init(&mt, 1008, 1031);
    ret = a->mas_walk(&mas);
    dump_mas("state walk spanning", &mas, ret);
    a->mas_pause(&mas);
    dump_mas("state spanning pause", &mas, NULL);
    outf("state mutate while paused=%d\n",
         a->mtree_store(&mt, 1009, fake_ptr(972), GFP_KERNEL));
    ret = a->mas_next_range(&mas, 1100);
    dump_mas("state paused nextrange", &mas, ret);
    ret = a->mas_prev_range(&mas, 900);
    dump_mas("state prevrange", &mas, ret);
    ret = a->mas_find_range(&mas, 1100);
    dump_mas("state findrange", &mas, ret);
    ret = a->mas_find_range_rev(&mas, 900);
    dump_mas("state findrange rev", &mas, ret);

    /* Exact store-into-occupied replacement and erase return/state. */
    mas = mas_init(&mt, 1009, 1009);
    old = a->mas_store(&mas, fake_ptr(973));
    dump_mas("state exact replace", &mas, old);
    mas = mas_init(&mt, 1009, 1009);
    old = a->mas_erase(&mas);
    dump_mas("state exact erase", &mas, old);

    /* Boundary queries at and beyond the population. */
    for (i = 0; i < sizeof(keys) / sizeof(keys[0]); i++) {
        ret = a->mt_next(&mt, keys[i], ULONG_MAX);
        outf("state mt_next %lu=%lx\n", keys[i], (unsigned long)ret);
        ret = a->mt_prev(&mt, keys[i], 0);
        outf("state mt_prev %lu=%lx\n", keys[i], (unsigned long)ret);
    }
    a->mtree_destroy(&mt);
    outf("state end rootnull=%u\n", mt.ma_root == NULL);
}

static uint64_t maple_rng_state;

static uint64_t maple_rnd64(void)
{
    uint64_t x = maple_rng_state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    maple_rng_state = x;
    return x;
}

static unsigned long maple_random_key(uint64_t r)
{
    unsigned long x = (unsigned long)(r >> 8);
    switch (r & 7) {
    case 0:
    case 1:
    case 2:
        return x % 1024;
    case 3:
        return (x % 256) * 16 + (x % 5);
    case 4:
        return (x % 128) * 4096 + (x % 17);
    case 5:
        return ULONG_MAX - (x % 256);
    case 6:
        return x % 1000000;
    default:
        return x;
    }
}

static unsigned long maple_random_len(uint64_t r)
{
    if ((r & 0x30) == 0x30)
        return 1 + ((r >> 24) % 512);
    return 1 + ((r >> 24) % 24);
}

static unsigned long maple_cap_last(unsigned long first, unsigned long len)
{
    if (len - 1 > ULONG_MAX - first)
        return ULONG_MAX;
    return first + len - 1;
}

static unsigned long maple_scan_checksum(struct maple_api *a, struct maple_tree *mt,
                                         unsigned long limit, unsigned long *count)
{
    unsigned long index = 0;
    unsigned long n = 0;
    unsigned long acc = 0x9e3779b97f4a7c15UL;
    void *ret;

    while (n < limit && (ret = a->mt_find(mt, &index, ULONG_MAX)) != NULL) {
        acc = (acc << 7) ^ (acc >> 9) ^ index ^ (unsigned long)ret;
        n++;
        if (index == ULONG_MAX)
            break;
        index++;
    }
    *count = n;
    return acc;
}

static void scenario_random_stateful(struct maple_api *a)
{
    struct maple_tree mt, dup;
    struct ma_state mas;
    unsigned long key, last, ptrbits, idx, count, checksum;
    unsigned long cyclic_next;
    uint64_t r;
    void *ret;
    int rr;
    size_t i;

    maple_rng_state = 0x6d61706c65313233ULL;
    mt_init_local(&mt, 0);
    outf("random begin\n");
    for (i = 0; i < 8000; i++) {
        if (i == 2000 || i == 5000) {
            checksum = maple_scan_checksum(a, &mt, 300, &count);
            outf("random checkpoint %lu scan n=%lu acc=%lx\n", i, count, checksum);
            a->mtree_destroy(&mt);
            mt_init_local(&mt, 0);
            outf("random rebuild %lu rootnull=%u\n", i, mt.ma_root == NULL);
        }
        r = maple_rnd64();
        key = maple_random_key(r);
        switch ((r >> 3) % 20) {
        case 0:
        case 1:
        case 2:
        case 3:
        case 4: {
            unsigned long len = maple_random_len(r);
            last = maple_cap_last(key, len);
            ptrbits = ((r >> 62) & 1) ? 0 :
                (0x200000UL + (((unsigned long)i + 1) << 4));
            rr = a->mtree_store_range(&mt, key, last,
                                      (void *)(uintptr_t)ptrbits, GFP_KERNEL);
            outf("rnd %lu sr key=%lu last=%lu ptr=%lx ret=%d\n",
                 i, key, last, ptrbits, rr);
            break;
        }
        case 5:
        case 6:
        case 7:
            ret = a->mtree_erase(&mt, key);
            outf("rnd %lu erase key=%lu ret=%lx\n", i, key, (unsigned long)ret);
            break;
        case 8:
            ptrbits = 0x200000UL + (((unsigned long)i + 10000) << 4);
            rr = a->mtree_insert(&mt, key, (void *)(uintptr_t)ptrbits, GFP_KERNEL);
            outf("rnd %lu ins key=%lu ptr=%lx ret=%d\n", i, key, ptrbits, rr);
            break;
        case 9: {
            unsigned long len = maple_random_len(r);
            last = maple_cap_last(key, len);
            if ((r >> 61) & 1) {
                unsigned long tmp = key;
                key = last;
                last = tmp;
            }
            ptrbits = 0x200000UL + (((unsigned long)i + 20000) << 4);
            rr = a->mtree_insert_range(&mt, key, last,
                                       (void *)(uintptr_t)ptrbits, GFP_KERNEL);
            outf("rnd %lu insr key=%lu last=%lu ptr=%lx ret=%d\n",
                 i, key, last, ptrbits, rr);
            break;
        }
        case 10:
        case 11:
        case 12:
            ret = a->mtree_load(&mt, key);
            outf("rnd %lu load key=%lu ret=%lx\n", i, key, (unsigned long)ret);
            break;
        case 13:
            ret = a->mt_next(&mt, key, ULONG_MAX);
            outf("rnd %lu next key=%lu ret=%lx\n", i, key, (unsigned long)ret);
            break;
        case 14:
            ret = a->mt_prev(&mt, key, 0);
            outf("rnd %lu prev key=%lu ret=%lx\n", i, key, (unsigned long)ret);
            break;
        case 15:
            mas = mas_init(&mt, key, key);
            ret = a->mas_find_range(&mas, key + 4096 < key ? ULONG_MAX : key + 4096);
            dump_mas("rnd masfind", &mas, ret);
            a->mas_pause(&mas);
            ret = a->mas_next_range(&mas, ULONG_MAX);
            dump_mas("rnd masnext", &mas, ret);
            break;
        case 16:
            mas = mas_init(&mt, key, key);
            ret = a->mas_store(&mas, fake_ptr(3000 + (i & 255)));
            dump_mas("rnd masstore", &mas, ret);
            break;
        case 17:
            mas = mas_init(&mt, key, key);
            ret = a->mas_erase(&mas);
            dump_mas("rnd maserase", &mas, ret);
            break;
        case 18:
            memset(&dup, 0, sizeof(dup));
            rr = a->mtree_dup(&mt, &dup, GFP_KERNEL);
            idx = key;
            ret = a->mtree_load(&dup, idx);
            outf("rnd %lu dup ret=%d probe=%lu val=%lx\n",
                 i, rr, idx, (unsigned long)ret);
            a->mtree_destroy(&dup);
            break;
        default:
            idx = key;
            ret = a->mt_find_after(&mt, &idx, ULONG_MAX);
            outf("rnd %lu findafter key=%lu idx=%lu ret=%lx\n",
                 i, key, idx, (unsigned long)ret);
            break;
        }
    }
    checksum = maple_scan_checksum(a, &mt, 500, &count);
    outf("random final scan n=%lu acc=%lx\n", count, checksum);
    a->mtree_destroy(&mt);
    outf("random end rootnull=%u flags=%x\n", mt.ma_root == NULL, mt.ma_flags);

    /* Allocation-tree random fragmentation and gap-search battery. */
    maple_rng_state = 0xadecaf00feed1234ULL;
    mt_init_local(&mt, MT_FLAGS_ALLOC_RANGE);
    cyclic_next = 0;
    outf("arandom begin\n");
    for (i = 0; i < 5000; i++) {
        unsigned long min, max, size, start;
        r = maple_rnd64();
        key = maple_random_key(r) % 8192;
        switch ((r >> 5) % 12) {
        case 0:
        case 1:
        case 2:
            min = (unsigned long)(r >> 17) % 4096;
            max = min + 32 + ((unsigned long)(r >> 29) % 4096);
            size = 1 + ((unsigned long)(r >> 41) % 96);
            start = 0;
            rr = a->mtree_alloc_range(&mt, &start, fake_ptr(4000 + (i & 511)),
                                      size, min, max, GFP_KERNEL);
            outf("arnd %lu alloc size=%lu min=%lu max=%lu ret=%d start=%lu\n",
                 i, size, min, max, rr, start);
            break;
        case 3:
            min = 0;
            max = 8192;
            size = 1 + ((unsigned long)(r >> 29) % 128);
            start = 0;
            rr = a->mtree_alloc_rrange(&mt, &start, fake_ptr(5000 + (i & 511)),
                                       size, min, max, GFP_KERNEL);
            outf("arnd %lu ralloc size=%lu ret=%d start=%lu\n", i, size, rr, start);
            break;
        case 4:
            start = 0;
            rr = a->mtree_alloc_cyclic(&mt, &start, fake_ptr(6000 + (i & 511)),
                                       0, 8191, &cyclic_next, GFP_KERNEL);
            outf("arnd %lu calloc ret=%d start=%lu next=%lu\n",
                 i, rr, start, cyclic_next);
            break;
        case 5:
        case 6:
            ptrbits = 0x200000UL + (((unsigned long)i + 30000) << 4);
            rr = a->mtree_store(&mt, key, (void *)(uintptr_t)ptrbits, GFP_KERNEL);
            outf("arnd %lu store key=%lu ret=%d\n", i, key, rr);
            break;
        case 7:
        case 8:
            ret = a->mtree_erase(&mt, key);
            outf("arnd %lu erase key=%lu ret=%lx\n", i, key, (unsigned long)ret);
            break;
        case 9:
            mas = mas_init(&mt, 0, 0);
            size = 1 + ((unsigned long)(r >> 29) % 128);
            rr = a->mas_empty_area(&mas, 0, 8191, size);
            outf("arnd %lu empty size=%lu ret=%d index=%lu last=%lu status=%u\n",
                 i, size, rr, mas.index, mas.last, mas.status);
            break;
        case 10:
            mas = mas_init(&mt, 8191, 8191);
            size = 1 + ((unsigned long)(r >> 29) % 128);
            rr = a->mas_empty_area_rev(&mas, 0, 8191, size);
            outf("arnd %lu emptyrev size=%lu ret=%d index=%lu last=%lu status=%u\n",
                 i, size, rr, mas.index, mas.last, mas.status);
            break;
        default:
            ret = a->mtree_load(&mt, key);
            outf("arnd %lu load key=%lu ret=%lx\n", i, key, (unsigned long)ret);
            break;
        }
    }
    checksum = maple_scan_checksum(a, &mt, 500, &count);
    outf("arandom final scan n=%lu acc=%lx\n", count, checksum);
    a->mtree_destroy(&mt);
    outf("arandom end rootnull=%u flags=%x\n", mt.ma_root == NULL, mt.ma_flags);
}

static void scenario_allocation_failure(struct maple_api *a)
{
    struct maple_tree mt;
    struct ma_state mas;
    int ret;
    bool nomem;
    size_t i;

    outf("fail begin\n");
    for (i = 0; i < 6; i++) {
        mt_init_local(&mt, 0);
        mas = mas_init(&mt, i * 128, i * 128 + 257);

        /* Persistent failure reaches the API as -ENOMEM even on sheaf paths. */
        alloc_fail_mode = 2;
        ret = a->mas_preallocate(&mas, fake_ptr(7000 + i), GFP_KERNEL);
        alloc_fail_mode = 0;
        outf("fail %lu prealloc ret=%d status=%u nodelow=%lx sheaf=%u alloc=%u\n",
             i, ret, mas.status, (unsigned long)mas.node & 0xffUL,
             mas.sheaf != NULL, mas.alloc != NULL);
        a->mas_destroy(&mas);

        /* A one-shot failure exercises the mas_nomem retry/reallocation path. */
        mas = mas_init(&mt, i * 128, i * 128 + 257);
        alloc_fail_mode = 1;
        alloc_fail_at = alloc_seq + 1;
        ret = a->mas_store_gfp(&mas, fake_ptr(7100 + i), GFP_KERNEL);
        outf("fail %lu storegfp ret=%d status=%u nodelow=%lx\n",
             i, ret, mas.status, (unsigned long)mas.node & 0xffUL);
        nomem = a->mas_nomem(&mas, GFP_KERNEL);
        outf("fail %lu nomem=%u status=%u\n", i, nomem, mas.status);
        a->mtree_destroy(&mt);
    }
    outf("fail end\n");
}

static void scenario_null_collapse(struct maple_api *a)
{
    struct maple_tree mt;
    size_t i;
    mt_init_local(&mt, 0);
    outf("collapse begin\n");
    for (i = 0; i < 180; i++)
        a->mtree_store(&mt, i, fake_ptr(600 + i), GFP_KERNEL);
    for (i = 0; i < 180; i += 2)
        print_ptr_result("collerase", i, a->mtree_erase(&mt, i));
    for (i = 1; i < 180; i += 2)
        outf("collload %lu=%lx\n", i, (unsigned long)a->mtree_load(&mt, i));
    for (i = 1; i < 180; i += 2)
        print_ptr_result("collerase2", i, a->mtree_erase(&mt, i));
    outf("collapse emptyroot=%u\n", mt.ma_root == NULL);
    a->mtree_destroy(&mt);
}

static void run_scenarios(struct maple_api *a)
{
    a->maple_tree_init();
    scenario_basic(a);
    scenario_ranges(a);
    scenario_iteration(a);
    scenario_alloc_tree(a);
    scenario_advanced_prealloc(a);
    scenario_duplication_rcu(a, false);
    scenario_duplication_rcu(a, true);
    scenario_upstream_fuzzer(a);
    scenario_state_machine(a);
    scenario_random_stateful(a);
    scenario_allocation_failure(a);
    scenario_null_collapse(a);
}

static int compare_events(void)
{
    size_t n0 = nevents[0], n1 = nevents[1];
    size_t n = n0 < n1 ? n0 : n1;
    size_t i;
    int bad = 0;
    if (n0 != n1) {
        printf("EVENT COUNT MISMATCH rust=%zu oracle=%zu\n", n0, n1);
        bad = 1;
    }
    for (i = 0; i < n; i++) {
        struct event *a = &events[0][i], *b = &events[1][i];
        if (a->kind != b->kind || a->a != b->a || a->b != b->b || a->c != b->c || a->d != b->d) {
            printf("EVENT MISMATCH at %zu: rust k%u %lx %lx %lx %lx oracle k%u %lx %lx %lx %lx\n",
                   i, a->kind, a->a, a->b, a->c, a->d,
                   b->kind, b->a, b->b, b->c, b->d);
            bad = 1;
            break;
        }
    }
    return bad;
}

#define BENCH_ENTRIES 512UL
#define BENCH_LOAD_ITERS 200000UL
#define BENCH_REPLACE_ITERS 100000UL
#define BENCH_SCAN_ROUNDS 300UL
#define BENCH_CHURN_ITERS 20000UL

struct bench_result {
    uint64_t build_ns;
    uint64_t load_ns;
    uint64_t replace_ns;
    uint64_t scan_ns;
    uint64_t churn_ns;
    uint64_t destroy_ns;
    unsigned long checksum;
};

static uint64_t bench_now_ns(void)
{
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0) {
        fprintf(stderr, "clock_gettime failed\n");
        exit(2);
    }
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
}

static unsigned long bench_mix(unsigned long acc, unsigned long key, unsigned long val)
{
    return (acc << 9) ^ (acc >> 11) ^ (key * 0x9e3779b97f4a7c15UL) ^ val;
}

static struct bench_result run_maple_benchmark(struct maple_api *a)
{
    struct bench_result r;
    struct maple_tree mt;
    unsigned long acc = 0x6a09e667f3bcc909UL;
    unsigned long scan_count = 0;
    unsigned long scan_acc;
    uint64_t start;
    uint64_t end;
    size_t i;
    unsigned long iter;
    unsigned long rep;
    unsigned long key;
    unsigned long index;
    unsigned long count;
    void *ret;
    int sret;

    memset(&r, 0, sizeof(r));
    mt_init_local(&mt, 0);

    start = bench_now_ns();
    for (i = 0; i < BENCH_ENTRIES; i++)
        (void)a->mtree_store(&mt, i * 32, fake_ptr(10000 + i), GFP_KERNEL);
    end = bench_now_ns();
    r.build_ns = end - start;

    maple_rng_state = 0x62656e63686d6170ULL;
    start = bench_now_ns();
    for (iter = 0; iter < BENCH_LOAD_ITERS; iter++) {
        uint64_t x = maple_rnd64();
        key = ((unsigned long)(x >> 8) % BENCH_ENTRIES) * 32;
        if ((x & 0x100) == 0)
            key += 1 + ((unsigned long)(x >> 24) & 7);
        ret = a->mtree_load(&mt, key);
        acc = bench_mix(acc, key, (unsigned long)ret);
    }
    end = bench_now_ns();
    r.load_ns = end - start;

    start = bench_now_ns();
    for (iter = 0; iter < BENCH_REPLACE_ITERS; iter++) {
        key = (iter % BENCH_ENTRIES) * 32;
        sret = a->mtree_store(&mt, key, fake_ptr(11000 + (iter & 15)), GFP_KERNEL);
        acc = bench_mix(acc, key, (unsigned long)sret);
    }
    end = bench_now_ns();
    r.replace_ns = end - start;

    start = bench_now_ns();
    for (rep = 0; rep < BENCH_SCAN_ROUNDS; rep++) {
        index = 0;
        count = 0;
        while ((ret = a->mt_find(&mt, &index, ULONG_MAX)) != NULL) {
            acc = bench_mix(acc, index, (unsigned long)ret);
            count++;
            if (index == ULONG_MAX)
                break;
            index++;
        }
        acc = bench_mix(acc, rep, count);
    }
    end = bench_now_ns();
    r.scan_ns = end - start;

    start = bench_now_ns();
    for (iter = 0; iter < BENCH_CHURN_ITERS; iter++) {
        key = (iter % BENCH_ENTRIES) * 32;
        ret = a->mtree_erase(&mt, key);
        acc = bench_mix(acc, key, (unsigned long)ret);
        sret = a->mtree_store(&mt, key, fake_ptr(12000 + (iter & 15)), GFP_KERNEL);
        acc = bench_mix(acc, key, (unsigned long)sret);
    }
    end = bench_now_ns();
    r.churn_ns = end - start;

    scan_acc = maple_scan_checksum(a, &mt, BENCH_ENTRIES * 2, &scan_count);
    r.checksum = acc ^ scan_acc ^ scan_count;

    start = bench_now_ns();
    a->mtree_destroy(&mt);
    end = bench_now_ns();
    r.destroy_ns = end - start;
    return r;
}

static struct bench_result bench_min(struct bench_result a, struct bench_result b)
{
    struct bench_result r = a;
    if (b.build_ns < r.build_ns)
        r.build_ns = b.build_ns;
    if (b.load_ns < r.load_ns)
        r.load_ns = b.load_ns;
    if (b.replace_ns < r.replace_ns)
        r.replace_ns = b.replace_ns;
    if (b.scan_ns < r.scan_ns)
        r.scan_ns = b.scan_ns;
    if (b.churn_ns < r.churn_ns)
        r.churn_ns = b.churn_ns;
    if (b.destroy_ns < r.destroy_ns)
        r.destroy_ns = b.destroy_ns;
    return r;
}

static void print_benchmark(const char *name, const struct bench_result *r)
{
    printf("maple benchmark %s build_ns=%llu load_ns=%llu replace_ns=%llu scan_ns=%llu churn_ns=%llu destroy_ns=%llu load_ns_per_op=%.3f replace_ns_per_op=%.3f churn_ns_per_pair=%.3f\n",
           name,
           (unsigned long long)r->build_ns,
           (unsigned long long)r->load_ns,
           (unsigned long long)r->replace_ns,
           (unsigned long long)r->scan_ns,
           (unsigned long long)r->churn_ns,
           (unsigned long long)r->destroy_ns,
           (double)r->load_ns / (double)BENCH_LOAD_ITERS,
           (double)r->replace_ns / (double)BENCH_REPLACE_ITERS,
           (double)r->churn_ns / (double)BENCH_CHURN_ITERS);
}

int main(void)
{
    cur_side = 0;
    reset_side(0);
    alloc_seq = 0;
    cache_seq = 0;
    run_scenarios(&rust_api);

    cur_side = 1;
    reset_side(1);
    alloc_seq = 0;
    cache_seq = 0;
    run_scenarios(&oracle_api);

    if (out_overflow[0] || out_overflow[1]) {
        printf("OUTPUT OVERFLOW rust=%d oracle=%d\n", out_overflow[0], out_overflow[1]);
        return 2;
    }
    if (event_overflow[0] || event_overflow[1]) {
        printf("EVENT OVERFLOW rust=%d oracle=%d\n", event_overflow[0], event_overflow[1]);
        return 2;
    }
    if (outlen[0] != outlen[1] || memcmp(outbuf[0], outbuf[1], outlen[0]) != 0) {
        size_t n = outlen[0] < outlen[1] ? outlen[0] : outlen[1];
        size_t i;
        for (i = 0; i < n; i++) {
            if (outbuf[0][i] != outbuf[1][i])
                break;
        }
        printf("OUTPUT MISMATCH rust_len=%zu oracle_len=%zu first=%zu\n", outlen[0], outlen[1], i);
        printf("--- rust around ---\n%.*s\n--- oracle around ---\n%.*s\n",
               1200, outbuf[0] + (i > 200 ? i - 200 : 0),
               1200, outbuf[1] + (i > 200 ? i - 200 : 0));
        return 1;
    }
    if (compare_events())
        return 1;
    printf("maple differential PASS: observations=%llu output=%zu events=%zu\n",
           observation_count, outlen[0], nevents[0]);
    printf("event kinds rust:");
    for (int i = 0; i < 24; i++)
        if (event_kind_counts[0][i])
            printf(" %d:%llu", i, event_kind_counts[0][i]);
    printf("\n");

    /* Timing is deliberately outside the byte-exact differential stream.
     * Two interleaved repetitions reduce host cache/frequency first-run bias;
     * the checksum still proves both implementations performed identical work.
     */
    events_enabled = false;
    cur_side = 0;
    struct bench_result rust_first = run_maple_benchmark(&rust_api);
    cur_side = 1;
    struct bench_result oracle_first = run_maple_benchmark(&oracle_api);
    cur_side = 1;
    struct bench_result oracle_second = run_maple_benchmark(&oracle_api);
    cur_side = 0;
    struct bench_result rust_second = run_maple_benchmark(&rust_api);
    struct bench_result rust_best = bench_min(rust_first, rust_second);
    struct bench_result oracle_best = bench_min(oracle_first, oracle_second);
    printf("maple benchmark checksums rust=%lx oracle=%lx\n",
           rust_best.checksum, oracle_best.checksum);
    if (rust_first.checksum != rust_second.checksum ||
        rust_first.checksum != oracle_first.checksum ||
        rust_first.checksum != oracle_second.checksum) {
        printf("BENCHMARK CHECKSUM MISMATCH rust=%lx/%lx oracle=%lx/%lx\n",
               rust_first.checksum, rust_second.checksum,
               oracle_first.checksum, oracle_second.checksum);
        return 1;
    }
    print_benchmark("rust", &rust_best);
    print_benchmark("oracle", &oracle_best);
    return 0;
}
