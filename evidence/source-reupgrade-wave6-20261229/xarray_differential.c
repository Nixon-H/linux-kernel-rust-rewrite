// SPDX-License-Identifier: GPL-2.0
/* Host differential harness for Linux lib/xarray.c oracle vs genuine Rust.
 * Validation-only; not part of the kernel build.  The oracle object is
 * objcopy-renamed and co-linked with the genuine object.  Both execute their
 * exact object machine code against the same modeled extern execution
 * environment.  Event capture covers every oracle extern class; pointer-valued
 * implementation details are intentionally normalized, while operation
 * ordering, gfp bits, lock flavours, bitmap arguments and allocation success
 * are exact.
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

typedef uint32_t gfp_t;
typedef uint32_t xa_mark_t;

struct list_head {
    struct list_head *next, *prev;
};
struct callback_head {
    struct callback_head *next;
    void (*func)(struct callback_head *head);
};
struct xarray {
    uint32_t xa_lock;
    gfp_t xa_flags;
    void *xa_head;
};
struct xa_node {
    unsigned char shift;
    unsigned char offset;
    unsigned char count;
    unsigned char nr_values;
    struct xa_node *parent;
    struct xarray *array;
    union {
        struct list_head private_list;
        struct callback_head rcu_head;
    } u;
    void *slots[64];
    union {
        unsigned long tags[3][1];
        unsigned long marks[3][1];
    } m;
};
struct xa_state {
    struct xarray *xa;
    unsigned long xa_index;
    unsigned char xa_shift;
    unsigned char xa_sibs;
    unsigned char xa_offset;
    unsigned char xa_pad;
    struct xa_node *xa_node;
    struct xa_node *xa_alloc;
    void (*xa_update)(struct xa_node *node);
    struct list_lru *xa_lru;
};
struct xa_limit { uint32_t min, max; };

_Static_assert(sizeof(struct xarray) == 16, "xarray size");
_Static_assert(offsetof(struct xarray, xa_head) == 8, "xa_head offset");
_Static_assert(sizeof(struct xa_node) == 576, "xa_node size");
_Static_assert(offsetof(struct xa_node, parent) == 8, "node parent offset");
_Static_assert(offsetof(struct xa_node, array) == 16, "node array offset");
_Static_assert(offsetof(struct xa_node, u) == 24, "node union offset");
_Static_assert(offsetof(struct xa_node, slots) == 40, "node slots offset");
_Static_assert(offsetof(struct xa_node, m) == 552, "node marks offset");
_Static_assert(sizeof(struct xa_state) == 56, "xa_state size");
_Static_assert(offsetof(struct xa_state, xa_node) == 24, "xas node offset");
_Static_assert(offsetof(struct xa_state, xa_update) == 40, "xas update offset");

#define XA_CHUNK_SHIFT 6U
#define XA_CHUNK_SIZE 64U
#define XA_CHUNK_MASK 63UL
#define XA_MAX_MARKS 3U
#define XA_PRESENT 8U
#define XA_FREE_MARK 0U
#define XA_MARK_0 0U
#define XA_MARK_1 1U
#define XA_MARK_2 2U
#define XA_FLAGS_TRACK_FREE 4U
#define XA_FLAGS_ZERO_BUSY 8U
#define XA_FLAGS_ALLOC_WRAPPED 16U
#define XA_FLAGS_ACCOUNT 32U
#define XA_FLAGS_MARK(mark) ((1U << 24) << (mark))
#define XA_FLAGS_ALLOC (XA_FLAGS_TRACK_FREE | XA_FLAGS_MARK(XA_FREE_MARK))
#define GFP_KERNEL 3264U
#define GFP_NOWAIT 10240U
#define XAS_BOUNDS ((struct xa_node *)1UL)
#define XAS_RESTART ((struct xa_node *)3UL)

static unsigned long canon_entry(unsigned long value);
static unsigned int alloc_map_len;

static unsigned long xa_mk_internal(unsigned long v) { return (v << 2) | 2; }
static unsigned long xa_mk_value(unsigned long v) { return (v << 1) | 1; }
static void *xa_mk_index(unsigned long v) { return (void *)xa_mk_value(v); }
#define XA_ZERO_ENTRY ((void *)xa_mk_internal(257))
#define XA_ERROR_ENOMEM ((void *)xa_mk_internal((unsigned long)-12))
#define XA_ERROR_EINVAL ((void *)xa_mk_internal((unsigned long)-22))
static long xa_err_value(const void *entry)
{
    unsigned long v = (unsigned long)entry;
    if ((v & 3) == 2 && v >= xa_mk_internal((unsigned long)-4095))
        return ((long)v) >> 2;
    return 0;
}
static void *xa_error_value(long err) { return (void *)xa_mk_internal((unsigned long)err); }

/* ------------------------------------------------------------------------
 * Extern execution-environment model and event capture.
 * --------------------------------------------------------------------- */

enum {
    EV_LOCK = 1,
    EV_UNLOCK,
    EV_ALLOC,
    EV_CALL_RCU,
    EV_RCU_FREE,
    EV_FIND_NEXT_BIT,
    EV_BITMAP_CLEAR,
    EV_PREEMPT_THUNK,
};

struct event {
    uint32_t kind;
    uint64_t a, b, c;
};

#define MAX_EVENTS 262144
static struct event events[2][MAX_EVENTS];
static size_t nevents[2];
static int event_overflow[2];
static int cur_side;
static unsigned long alloc_seq;
static unsigned long alloc_fail_at;
static int alloc_fail_mode; /* 0 never, 1 once, 2 always */
static unsigned long update_calls;
static unsigned long long observation_count;
static unsigned long long event_kind_counts[2][16];

static char outbuf[2][524288];
static size_t outlen[2];
static int out_overflow[2];

static void event_log(uint32_t kind, uint64_t a, uint64_t b, uint64_t c)
{
    size_t n = nevents[cur_side];
    if (n < MAX_EVENTS) {
        events[cur_side][n].kind = kind;
        events[cur_side][n].a = a;
        events[cur_side][n].b = b;
        events[cur_side][n].c = c;
    } else {
        event_overflow[cur_side] = 1;
    }
    nevents[cur_side]++;
    if (kind < 16)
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
    alloc_map_len = 0;
}

/* User x86-64 Linux leaves %gs base at zero, the property this host harness
 * relies on for the exact kernel preempt-count inc/dec instructions.  The
 * variable is the storage targeted by those instructions.
 */
unsigned long __preempt_count;

void preempt_schedule_model(void)
{
    event_log(EV_PREEMPT_THUNK, __preempt_count, 0, 0);
}

/* The real x86 thunk deliberately saves every integer caller-saved register
 * before calling the scheduler body (arch/x86/entry/thunk.S).  That is part
 * of the execution-environment contract: rcu_read_unlock() may be open-coded
 * immediately before a value return, so the thunk must not disturb rax or
 * any other caller-saved register.  Model that exact register discipline.
 */
__attribute__((naked)) void preempt_schedule_thunk(void)
{
    __asm__ volatile(
        "pushq %rbp\n\t"
        "movq %rsp, %rbp\n\t"
        "pushq %rdi\n\t"
        "pushq %rsi\n\t"
        "pushq %rdx\n\t"
        "pushq %rcx\n\t"
        "pushq %rax\n\t"
        "pushq %r8\n\t"
        "pushq %r9\n\t"
        "pushq %r10\n\t"
        "pushq %r11\n\t"
        "call preempt_schedule_model\n\t"
        "popq %r11\n\t"
        "popq %r10\n\t"
        "popq %r9\n\t"
        "popq %r8\n\t"
        "popq %rax\n\t"
        "popq %rcx\n\t"
        "popq %rdx\n\t"
        "popq %rsi\n\t"
        "popq %rdi\n\t"
        "popq %rbp\n\t"
        "ret\n\t");
}

void _raw_spin_lock(void *lock) { event_log(EV_LOCK, 0, 0, 0); (void)lock; }
void _raw_spin_lock_bh(void *lock) { event_log(EV_LOCK, 1, 0, 0); (void)lock; }
void _raw_spin_lock_irq(void *lock) { event_log(EV_LOCK, 2, 0, 0); (void)lock; }
unsigned long _raw_spin_lock_irqsave(void *lock)
{
    event_log(EV_LOCK, 3, 0, 0);
    (void)lock;
    return 0x246UL;
}
void _raw_spin_unlock(void *lock) { event_log(EV_UNLOCK, 0, 0, 0); (void)lock; }
void _raw_spin_unlock_bh(void *lock) { event_log(EV_UNLOCK, 1, 0, 0); (void)lock; }
void _raw_spin_unlock_irq(void *lock) { event_log(EV_UNLOCK, 2, 0, 0); (void)lock; }
void _raw_spin_unlock_irqrestore(void *lock, unsigned long flags)
{
    event_log(EV_UNLOCK, 3, flags, 0);
    (void)lock;
}

static int fake_cache_object;
void *radix_tree_node_cachep = &fake_cache_object;

/* Node pointers are object identities, not semantic integers.  glibc may
 * legitimately recycle a different host address across the two sequential
 * implementation runs even when the kernel-level allocation/failure event
 * sequence is identical.  Canonicalize any exposed node identity to the
 * deterministic allocation ordinal; all controlled payload pointers remain
 * exact constants and are not canonicalized.
 */
#define ALLOC_MAP_SIZE 65536
static void *alloc_map_ptr[ALLOC_MAP_SIZE];
static unsigned long alloc_map_seq[ALLOC_MAP_SIZE];
static unsigned int alloc_map_len;

static void alloc_map_record(void *ptr, unsigned long seq)
{
    unsigned int i;
    for (i = 0; i < alloc_map_len; i++) {
        if (alloc_map_ptr[i] == ptr) {
            alloc_map_seq[i] = seq;
            return;
        }
    }
    if (alloc_map_len < ALLOC_MAP_SIZE) {
        alloc_map_ptr[alloc_map_len] = ptr;
        alloc_map_seq[alloc_map_len] = seq;
        alloc_map_len++;
    }
}

static unsigned long canon_entry(unsigned long value)
{
    unsigned int i;
    for (i = 0; i < alloc_map_len; i++) {
        if ((unsigned long)alloc_map_ptr[i] == value)
            return 0xcb00000000000000UL + alloc_map_seq[i];
        if ((value & 3) == 2 && (unsigned long)alloc_map_ptr[i] == value - 2)
            return (0xca00000000000000UL + alloc_map_seq[i]) | 2;
    }
    return value;
}

static bool allocation_should_fail(unsigned long seq)
{
    if (alloc_fail_mode == 2)
        return true;
    return alloc_fail_mode == 1 && seq == alloc_fail_at;
}

void *kmem_cache_alloc_lru_noprof(void *cache, void *lru, gfp_t gfp)
{
    struct xa_node *node;
    bool fail;

    alloc_seq++;
    fail = allocation_should_fail(alloc_seq);
    event_log(EV_ALLOC, alloc_seq, gfp, fail ? 0 : 1);
    (void)cache;
    (void)lru;
    if (fail)
        return NULL;

    node = calloc(1, sizeof(*node));
    if (!node) {
        fprintf(stderr, "host calloc failed\n");
        exit(2);
    }
    /* radix_tree_node_ctor(): zeroed object plus initialized private list. */
    node->u.private_list.next = &node->u.private_list;
    node->u.private_list.prev = &node->u.private_list;
    alloc_map_record(node, alloc_seq);
    return node;
}

void radix_tree_node_rcu_free(struct callback_head *head)
{
    struct xa_node *node = (struct xa_node *)((char *)head - offsetof(struct xa_node, u));

    event_log(EV_RCU_FREE, node->count, node->nr_values, node->shift);
    memset(node->slots, 0, sizeof(node->slots));
    memset(node->m.marks, 0, sizeof(node->m.marks));
    node->u.private_list.next = &node->u.private_list;
    node->u.private_list.prev = &node->u.private_list;
    free(node);
}

void call_rcu(struct callback_head *head, void (*func)(struct callback_head *head))
{
    event_log(EV_CALL_RCU, func == radix_tree_node_rcu_free, 0, 0);
    func(head);
}

unsigned long _find_next_bit(const unsigned long *addr, unsigned long size, unsigned long offset)
{
    unsigned long bit;

    event_log(EV_FIND_NEXT_BIT, size, offset, 0);
    for (bit = offset; bit < size; bit++) {
        if (addr[bit / (8 * sizeof(unsigned long))] & (1UL << (bit % (8 * sizeof(unsigned long)))))
            break;
    }
    return bit;
}

void __bitmap_clear(unsigned long *map, unsigned int start, int len)
{
    int i;

    event_log(EV_BITMAP_CLEAR, start, len, 0);
    for (i = 0; i < len; i++) {
        unsigned int bit = start + (unsigned int)i;
        map[bit / (8 * sizeof(unsigned long))] &= ~(1UL << (bit % (8 * sizeof(unsigned long))));
    }
}

/* ------------------------------------------------------------------------
 * API vtables.  Oracle symbols are renamed by the runner script.
 * --------------------------------------------------------------------- */

struct xarray_api {
    void *(*xas_load)(struct xa_state *);
    void (*xas_destroy)(struct xa_state *);
    bool (*xas_nomem)(struct xa_state *, gfp_t);
    void (*xas_create_range)(struct xa_state *);
    void *(*xas_store)(struct xa_state *, void *);
    bool (*xas_get_mark)(struct xa_state *, xa_mark_t);
    void (*xas_set_mark)(struct xa_state *, xa_mark_t);
    void (*xas_clear_mark)(struct xa_state *, xa_mark_t);
    void (*xas_init_marks)(struct xa_state *);
    void (*xas_split_alloc)(struct xa_state *, void *, unsigned int, gfp_t);
    void (*xas_split)(struct xa_state *, void *, unsigned int);
    unsigned int (*xas_try_split_min_order)(unsigned int);
    void (*xas_try_split)(struct xa_state *, void *, unsigned int);
    void (*xas_pause)(struct xa_state *);
    void *(*__xas_prev)(struct xa_state *);
    void *(*__xas_next)(struct xa_state *);
    void *(*xas_find)(struct xa_state *, unsigned long);
    void *(*xas_find_marked)(struct xa_state *, unsigned long, xa_mark_t);
    void *(*xas_find_conflict)(struct xa_state *);
    void *(*xa_load)(struct xarray *, unsigned long);
    void *(*__xa_erase)(struct xarray *, unsigned long);
    void *(*xa_erase)(struct xarray *, unsigned long);
    void *(*__xa_store)(struct xarray *, unsigned long, void *, gfp_t);
    void *(*xa_store)(struct xarray *, unsigned long, void *, gfp_t);
    void *(*__xa_cmpxchg)(struct xarray *, unsigned long, void *, void *, gfp_t);
    int (*__xa_insert)(struct xarray *, unsigned long, void *, gfp_t);
    void *(*xa_store_range)(struct xarray *, unsigned long, unsigned long, void *, gfp_t);
    int (*xas_get_order)(struct xa_state *);
    int (*xa_get_order)(struct xarray *, unsigned long);
    int (*__xa_alloc)(struct xarray *, uint32_t *, void *, struct xa_limit, gfp_t);
    int (*__xa_alloc_cyclic)(struct xarray *, uint32_t *, void *, struct xa_limit, uint32_t *, gfp_t);
    void (*__xa_set_mark)(struct xarray *, unsigned long, xa_mark_t);
    void (*__xa_clear_mark)(struct xarray *, unsigned long, xa_mark_t);
    bool (*xa_get_mark)(struct xarray *, unsigned long, xa_mark_t);
    void (*xa_set_mark)(struct xarray *, unsigned long, xa_mark_t);
    void (*xa_clear_mark)(struct xarray *, unsigned long, xa_mark_t);
    void *(*xa_find)(struct xarray *, unsigned long *, unsigned long, xa_mark_t);
    void *(*xa_find_after)(struct xarray *, unsigned long *, unsigned long, xa_mark_t);
    unsigned int (*xa_extract)(struct xarray *, void **, unsigned long, unsigned long, unsigned int, xa_mark_t);
    void (*xa_delete_node)(struct xa_node *, void (*)(struct xa_node *));
    void (*xa_destroy)(struct xarray *);
};

#define DECLARE_XARRAY_API(P) \
    void *P##xas_load(struct xa_state *); \
    void P##xas_destroy(struct xa_state *); \
    bool P##xas_nomem(struct xa_state *, gfp_t); \
    void P##xas_create_range(struct xa_state *); \
    void *P##xas_store(struct xa_state *, void *); \
    bool P##xas_get_mark(struct xa_state *, xa_mark_t); \
    void P##xas_set_mark(struct xa_state *, xa_mark_t); \
    void P##xas_clear_mark(struct xa_state *, xa_mark_t); \
    void P##xas_init_marks(struct xa_state *); \
    void P##xas_split_alloc(struct xa_state *, void *, unsigned int, gfp_t); \
    void P##xas_split(struct xa_state *, void *, unsigned int); \
    unsigned int P##xas_try_split_min_order(unsigned int); \
    void P##xas_try_split(struct xa_state *, void *, unsigned int); \
    void P##xas_pause(struct xa_state *); \
    void *P##__xas_prev(struct xa_state *); \
    void *P##__xas_next(struct xa_state *); \
    void *P##xas_find(struct xa_state *, unsigned long); \
    void *P##xas_find_marked(struct xa_state *, unsigned long, xa_mark_t); \
    void *P##xas_find_conflict(struct xa_state *); \
    void *P##xa_load(struct xarray *, unsigned long); \
    void *P##__xa_erase(struct xarray *, unsigned long); \
    void *P##xa_erase(struct xarray *, unsigned long); \
    void *P##__xa_store(struct xarray *, unsigned long, void *, gfp_t); \
    void *P##xa_store(struct xarray *, unsigned long, void *, gfp_t); \
    void *P##__xa_cmpxchg(struct xarray *, unsigned long, void *, void *, gfp_t); \
    int P##__xa_insert(struct xarray *, unsigned long, void *, gfp_t); \
    void *P##xa_store_range(struct xarray *, unsigned long, unsigned long, void *, gfp_t); \
    int P##xas_get_order(struct xa_state *); \
    int P##xa_get_order(struct xarray *, unsigned long); \
    int P##__xa_alloc(struct xarray *, uint32_t *, void *, struct xa_limit, gfp_t); \
    int P##__xa_alloc_cyclic(struct xarray *, uint32_t *, void *, struct xa_limit, uint32_t *, gfp_t); \
    void P##__xa_set_mark(struct xarray *, unsigned long, xa_mark_t); \
    void P##__xa_clear_mark(struct xarray *, unsigned long, xa_mark_t); \
    bool P##xa_get_mark(struct xarray *, unsigned long, xa_mark_t); \
    void P##xa_set_mark(struct xarray *, unsigned long, xa_mark_t); \
    void P##xa_clear_mark(struct xarray *, unsigned long, xa_mark_t); \
    void *P##xa_find(struct xarray *, unsigned long *, unsigned long, xa_mark_t); \
    void *P##xa_find_after(struct xarray *, unsigned long *, unsigned long, xa_mark_t); \
    unsigned int P##xa_extract(struct xarray *, void **, unsigned long, unsigned long, unsigned int, xa_mark_t); \
    void P##xa_delete_node(struct xa_node *, void (*)(struct xa_node *)); \
    void P##xa_destroy(struct xarray *)

DECLARE_XARRAY_API();
DECLARE_XARRAY_API(oracle_);

#define INIT_XARRAY_API(P) { \
    .xas_load = P##xas_load, .xas_destroy = P##xas_destroy, \
    .xas_nomem = P##xas_nomem, .xas_create_range = P##xas_create_range, \
    .xas_store = P##xas_store, .xas_get_mark = P##xas_get_mark, \
    .xas_set_mark = P##xas_set_mark, .xas_clear_mark = P##xas_clear_mark, \
    .xas_init_marks = P##xas_init_marks, .xas_split_alloc = P##xas_split_alloc, \
    .xas_split = P##xas_split, .xas_try_split_min_order = P##xas_try_split_min_order, \
    .xas_try_split = P##xas_try_split, .xas_pause = P##xas_pause, \
    .__xas_prev = P##__xas_prev, .__xas_next = P##__xas_next, \
    .xas_find = P##xas_find, .xas_find_marked = P##xas_find_marked, \
    .xas_find_conflict = P##xas_find_conflict, .xa_load = P##xa_load, \
    .__xa_erase = P##__xa_erase, .xa_erase = P##xa_erase, \
    .__xa_store = P##__xa_store, .xa_store = P##xa_store, \
    .__xa_cmpxchg = P##__xa_cmpxchg, .__xa_insert = P##__xa_insert, \
    .xa_store_range = P##xa_store_range, .xas_get_order = P##xas_get_order, \
    .xa_get_order = P##xa_get_order, .__xa_alloc = P##__xa_alloc, \
    .__xa_alloc_cyclic = P##__xa_alloc_cyclic, .__xa_set_mark = P##__xa_set_mark, \
    .__xa_clear_mark = P##__xa_clear_mark, .xa_get_mark = P##xa_get_mark, \
    .xa_set_mark = P##xa_set_mark, .xa_clear_mark = P##xa_clear_mark, \
    .xa_find = P##xa_find, .xa_find_after = P##xa_find_after, \
    .xa_extract = P##xa_extract, .xa_delete_node = P##xa_delete_node, \
    .xa_destroy = P##xa_destroy, \
}

static struct xarray_api rust_api = INIT_XARRAY_API();
static struct xarray_api oracle_api = INIT_XARRAY_API(oracle_);

/* ------------------------------------------------------------------------
 * Scenario helpers.
 * --------------------------------------------------------------------- */

static void xa_init(struct xarray *xa, gfp_t flags)
{
    memset(xa, 0, sizeof(*xa));
    xa->xa_flags = flags;
}

static struct xa_state mkxas(struct xarray *xa, unsigned long index)
{
    struct xa_state xas;
    memset(&xas, 0, sizeof(xas));
    xas.xa = xa;
    xas.xa_index = index;
    xas.xa_node = XAS_RESTART;
    return xas;
}

static void xas_set_order_local(struct xa_state *xas, unsigned long index, unsigned int order)
{
    xas->xa_index = order < 64 ? (index >> order) << order : 0;
    xas->xa_shift = (unsigned char)(order - (order % XA_CHUNK_SHIFT));
    xas->xa_sibs = (unsigned char)((1U << (order % XA_CHUNK_SHIFT)) - 1);
    xas->xa_node = XAS_RESTART;
}

static void xas_set_err_local(struct xa_state *xas, long err)
{
    xas->xa_node = (struct xa_node *)xa_error_value(err);
}

static void *fake_ptr(unsigned long n)
{
    return (void *)(0x200000UL + (n << 4));
}

static void print_result(const char *op, unsigned long index, const void *ret)
{
    outf("%s(%lu)=%lx err=%ld\n", op, index, canon_entry((unsigned long)ret), xa_err_value(ret));
}

static void *store_order(struct xarray_api *a, struct xarray *xa,
                         unsigned long index, unsigned int order, void *entry, gfp_t gfp)
{
    struct xa_state xas = mkxas(xa, index);
    void *ret;
    xas_set_order_local(&xas, index, order);
    do {
        ret = a->xas_store(&xas, entry);
    } while (a->xas_nomem(&xas, gfp));
    return ret;
}

static void probe_indices(struct xarray_api *a, struct xarray *xa,
                          const unsigned long *indices, size_t n)
{
    size_t i;
    for (i = 0; i < n; i++) {
        void *entry = a->xa_load(xa, indices[i]);
        int order = a->xa_get_order(xa, indices[i]);
        outf("probe %lu entry=%lx order=%d m%u%u%u\n", indices[i],
             canon_entry((unsigned long)entry), order,
             a->xa_get_mark(xa, indices[i], 0),
             a->xa_get_mark(xa, indices[i], 1),
             a->xa_get_mark(xa, indices[i], 2));
    }
}

/* Dense/sparse indices, encoding round trips, cmpxchg/insert exactness and
 * boundary indices including zero and ULONG_MAX.
 */
static void scenario_basic(struct xarray_api *a)
{
    struct xarray xa;
    static const unsigned long idxs[] = {
        0, 1, 2, 3, 7, 8, 15, 16, 63, 64, 65, 127, 128,
        4095, 4096, 4097, 65535, 65536, (1UL << 24),
        ULONG_MAX - 1, ULONG_MAX
    };
    size_t i;

    xa_init(&xa, 0);
    outf("basic begin\n");
    for (i = 0; i < sizeof(idxs) / sizeof(idxs[0]); i++) {
        void *ret = a->xa_store(&xa, idxs[i], fake_ptr(i + 1), GFP_KERNEL);
        print_result("store", idxs[i], ret);
    }
    probe_indices(a, &xa, idxs, sizeof(idxs) / sizeof(idxs[0]));

    for (i = 0; i < 8; i++) {
        void *ret = a->xa_erase(&xa, idxs[i]);
        print_result("erase", idxs[i], ret);
        outf("posterase %lu %lx\n", idxs[i], canon_entry((unsigned long)a->xa_load(&xa, idxs[i])));
    }

    /* Value encoding is passed through exactly by xa_store/xa_load. */
    for (i = 0; i < 8; i++) {
        unsigned long index = 1000 + i * 97;
        a->xa_store(&xa, index, xa_mk_index(i * 12345), GFP_KERNEL);
        outf("value %lu %lx\n", index, canon_entry((unsigned long)a->xa_load(&xa, index)));
    }

    /* insert/cmpxchg exact return paths */
    outf("insert1 %d\n", a->__xa_insert(&xa, 777, fake_ptr(77), GFP_KERNEL));
    outf("insert2 %d\n", a->__xa_insert(&xa, 777, fake_ptr(78), GFP_KERNEL));
    print_result("cmpx-wrong", 777, a->__xa_cmpxchg(&xa, 777, fake_ptr(1), fake_ptr(99), GFP_KERNEL));
    print_result("cmpx-right", 777, a->__xa_cmpxchg(&xa, 777, fake_ptr(77), fake_ptr(99), GFP_KERNEL));
    print_result("cmpx-null", 777, a->__xa_cmpxchg(&xa, 777, fake_ptr(99), NULL, GFP_KERNEL));
    outf("advanced-store %lx\n", (unsigned long)a->__xa_store(&xa, 5, XA_ZERO_ENTRY, GFP_KERNEL));

    a->xa_destroy(&xa);
    outf("basic end emptyload=%lx\n", canon_entry((unsigned long)a->xa_load(&xa, 0)));
    outf("finalhead=%lx flags=%x\n", canon_entry((unsigned long)xa.xa_head), xa.xa_flags);
}

/* Marks, find, find_after and extract for present and marked entries. */
static void scenario_marks(struct xarray_api *a)
{
    struct xarray xa;
    unsigned long indices[] = { 0, 3, 5, 64, 70, 500, 4096, 8191, 1UL << 20 };
    void *dst[32];
    size_t i;
    unsigned long at;
    unsigned int n;

    xa_init(&xa, 0);
    for (i = 0; i < sizeof(indices) / sizeof(indices[0]); i++)
        a->xa_store(&xa, indices[i], fake_ptr(i + 10), GFP_KERNEL);

    for (i = 0; i < sizeof(indices) / sizeof(indices[0]); i++) {
        if (i % 2 == 0)
            a->xa_set_mark(&xa, indices[i], XA_MARK_0);
        if (i % 3 == 0)
            a->__xa_set_mark(&xa, indices[i], XA_MARK_1);
        if (i % 5 == 0)
            a->xa_set_mark(&xa, indices[i], XA_MARK_2);
    }
    probe_indices(a, &xa, indices, sizeof(indices) / sizeof(indices[0]));

    for (xa_mark_t mark = 0; mark < XA_MAX_MARKS; mark++) {
        at = 0;
        for (;;) {
            void *entry = a->xa_find(&xa, &at, ULONG_MAX, mark);
            if (!entry)
                break;
            outf("find-mark %u at=%lu entry=%lx\n", mark, at, canon_entry((unsigned long)entry));
            if (at == ULONG_MAX)
                break;
            at++;
        }
    }

    at = 0;
    for (;;) {
        void *entry = a->xa_find_after(&xa, &at, ULONG_MAX, XA_PRESENT);
        if (!entry)
            break;
        outf("find-after at=%lu entry=%lx\n", at, canon_entry((unsigned long)entry));
        if (at == ULONG_MAX)
            break;
    }

    memset(dst, 0, sizeof(dst));
    n = a->xa_extract(&xa, dst, 0, ULONG_MAX, 20, XA_PRESENT);
    outf("extract-present n=%u", n);
    for (i = 0; i < n; i++)
        outf(" %lx", canon_entry((unsigned long)dst[i]));
    outf("\n");
    memset(dst, 0, sizeof(dst));
    n = a->xa_extract(&xa, dst, 0, ULONG_MAX, 20, XA_MARK_1);
    outf("extract-mark1 n=%u", n);
    for (i = 0; i < n; i++)
        outf(" %lx", canon_entry((unsigned long)dst[i]));
    outf("\n");

    a->__xa_clear_mark(&xa, 0, XA_MARK_0);
    a->xa_clear_mark(&xa, 64, XA_MARK_0);
    probe_indices(a, &xa, indices, 4);
    a->xa_destroy(&xa);
}

/* XA_FLAGS_ALLOC and cyclic allocation, including wrap/error return shape. */
static void scenario_alloc(struct xarray_api *a)
{
    struct xarray xa;
    struct xa_limit limit;
    uint32_t id = 0, next = 0;
    int ret;
    unsigned int round;

    xa_init(&xa, XA_FLAGS_ALLOC);
    for (round = 0; round < 8; round++) {
        limit.min = 0;
        limit.max = 9;
        ret = a->__xa_alloc(&xa, &id, fake_ptr(round + 100), limit, GFP_KERNEL);
        outf("alloc round=%u ret=%d id=%u\n", round, ret, id);
    }
    next = 8;
    for (round = 0; round < 7; round++) {
        limit.min = 0;
        limit.max = 9;
        ret = a->__xa_alloc_cyclic(&xa, &id, fake_ptr(round + 200), limit, &next, GFP_KERNEL);
        outf("cyclic round=%u ret=%d id=%u next=%u flags=%x\n", round, ret, id, next, xa.xa_flags);
    }
    a->xa_destroy(&xa);

    xa_init(&xa, XA_FLAGS_ALLOC);
    limit.min = 3;
    limit.max = 4;
    for (round = 0; round < 4; round++) {
        ret = a->__xa_alloc(&xa, &id, fake_ptr(round + 300), limit, GFP_KERNEL);
        outf("smallalloc round=%u ret=%d id=%u\n", round, ret, id);
    }
    a->xa_destroy(&xa);
}

/* Multi-order stores, order queries, store_range and erase/shrink behavior. */
static void scenario_multi(struct xarray_api *a)
{
    struct xarray xa;
    static const struct { unsigned long base; unsigned int order; } cases[] = {
        {0, 0}, {64, 1}, {128, 3}, {512, 6}, {4096, 8},
        {1UL << 20, 4}, {ULONG_MAX - 15, 4}
    };
    unsigned long probes[32];
    size_t nprobes = 0;
    size_t i;
    unsigned int k;

    xa_init(&xa, 0);
    for (i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
        void *ret = store_order(a, &xa, cases[i].base, cases[i].order,
                                fake_ptr(i + 40), GFP_KERNEL);
        outf("store-order base=%lu order=%u ret=%lx\n", cases[i].base, cases[i].order,
             (unsigned long)ret);
        for (k = 0; k < (1U << cases[i].order); k++) {
            if ((k == 0 || k == 1 || k == (1U << cases[i].order) - 1) && nprobes < 32)
                probes[nprobes++] = cases[i].base + k;
        }
    }
    probe_indices(a, &xa, probes, nprobes);

    print_result("range-aligned", 0, a->xa_store_range(&xa, 2048, 2175, fake_ptr(90), GFP_KERNEL));
    print_result("range-unaligned", 0, a->xa_store_range(&xa, 2051, 2170, fake_ptr(91), GFP_KERNEL));
    print_result("range-single", 0, a->xa_store_range(&xa, 3000, 3000, fake_ptr(92), GFP_KERNEL));
    print_result("range-invalid", 0, a->xa_store_range(&xa, 20, 10, fake_ptr(93), GFP_KERNEL));
    print_result("range-internal", 0, a->xa_store_range(&xa, 20, 30, XA_ZERO_ENTRY, GFP_KERNEL));
    for (i = 2048; i <= 2176; i += 16)
        outf("range-probe %lu %lx order=%d\n", i,
             canon_entry((unsigned long)a->xa_load(&xa, i)), a->xa_get_order(&xa, i));
    outf("range-probe-tail %lx\n", canon_entry((unsigned long)a->xa_load(&xa, 2175)));

    print_result("erase-multi", 128, a->xa_erase(&xa, 128));
    probe_indices(a, &xa, probes, 8);
    a->xa_destroy(&xa);
}

/* Iteration: xas_find, xas_pause/restart behavior, next/prev and marked scans. */
static void scenario_iteration(struct xarray_api *a)
{
    struct xarray xa;
    struct xa_state xas;
    unsigned long indices[] = { 0, 1, 2, 5, 8, 13, 63, 64, 65, 100, 4096, 5000, 1UL << 18 };
    size_t i;
    unsigned int count;
    void *entry;

    xa_init(&xa, 0);
    for (i = 0; i < sizeof(indices) / sizeof(indices[0]); i++)
        a->xa_store(&xa, indices[i], xa_mk_index(indices[i]), GFP_KERNEL);
    a->xa_set_mark(&xa, 5, XA_MARK_0);
    a->xa_set_mark(&xa, 64, XA_MARK_0);
    a->xa_set_mark(&xa, 4096, XA_MARK_0);

    xas = mkxas(&xa, 0);
    count = 0;
    while ((entry = a->xas_find(&xas, ULONG_MAX)) != NULL && count < 100) {
        outf("iter idx=%lu entry=%lx off=%u\n", xas.xa_index, canon_entry((unsigned long)entry), xas.xa_offset);
        count++;
        if ((count % 4) == 0)
            a->xas_pause(&xas);
    }
    outf("iter-count %u terminal-index=%lu node=%lx\n", count, xas.xa_index, canon_entry((unsigned long)xas.xa_node));

    xas = mkxas(&xa, 0);
    count = 0;
    while ((entry = a->xas_find_marked(&xas, ULONG_MAX, XA_MARK_0)) != NULL && count < 20) {
        outf("marked idx=%lu entry=%lx\n", xas.xa_index, canon_entry((unsigned long)entry));
        count++;
    }

    xas = mkxas(&xa, 1);
    entry = a->__xas_next(&xas);
    outf("next1 idx=%lu entry=%lx\n", xas.xa_index, canon_entry((unsigned long)entry));
    entry = a->__xas_next(&xas);
    outf("next2 idx=%lu entry=%lx\n", xas.xa_index, canon_entry((unsigned long)entry));
    entry = a->__xas_prev(&xas);
    outf("prev idx=%lu entry=%lx\n", xas.xa_index, canon_entry((unsigned long)entry));

    a->xa_destroy(&xa);
}

/* create_range conflict machinery and split/try_split multi-index mechanics. */
static void scenario_ranges_splits(struct xarray_api *a)
{
    struct xarray xa;
    struct xa_state xas;
    unsigned int order;
    unsigned int i;

    xa_init(&xa, 0);
    for (order = 0; order <= 20; order++)
        outf("min-order %u %u\n", order, a->xas_try_split_min_order(order));

    /* create_range on a conflict-free order-4 extent, then probe erase shape. */
    xas = mkxas(&xa, 256);
    xas_set_order_local(&xas, 256, 4);
    print_result("conflict-initial", 256, a->xas_find_conflict(&xas));
    a->xas_create_range(&xas);
    for (i = 0; i < 16; i++) {
        print_result("range-piece", 256 + i, a->xas_store(&xas, xa_mk_index(256 + i)));
        (void)a->__xas_next(&xas);
    }
    for (i = 0; i < 16; i += 3)
        outf("cr-probe %u %lx\n", 256 + i, (unsigned long)a->xa_load(&xa, 256 + i));
    a->xa_destroy(&xa);

    /* Exact upstream split shape: split order-5 into order-2 chunks. */
    xa_init(&xa, 0);
    (void)store_order(a, &xa, 1024, 5, fake_ptr(500), GFP_KERNEL);
    a->xa_set_mark(&xa, 1024, XA_MARK_1);
    xas = mkxas(&xa, 1024);
    xas_set_order_local(&xas, 1024, 2);
    a->xas_split_alloc(&xas, fake_ptr(500), 5, GFP_KERNEL);
    a->xas_split(&xas, fake_ptr(500), 5);
    for (i = 0; i < (1U << 5); i += (1U << 2))
        print_result("split-canon", 1024 + i, a->__xa_store(&xa, 1024 + i,
                         xa_mk_index(1024 + i), GFP_NOWAIT));
    for (i = 0; i < (1U << 5); i += 5)
        outf("split-probe %u %lx order=%d mark1=%u\n", 1024 + i,
             (unsigned long)a->xa_load(&xa, 1024 + i),
             a->xa_get_order(&xa, 1024 + i), a->xa_get_mark(&xa, 1024 + i, XA_MARK_1));
    a->xa_destroy(&xa);

    /* try_split success shape for order-4 to order-1. */
    xa_init(&xa, 0);
    (void)store_order(a, &xa, 2048, 4, fake_ptr(600), GFP_KERNEL);
    xas = mkxas(&xa, 2048);
    xas_set_order_local(&xas, 2048, 1);
    xas_set_err_local(&xas, -12);
    outf("try-nomem %d\n", a->xas_nomem(&xas, GFP_KERNEL));
    a->xas_try_split(&xas, fake_ptr(600), 4);
    outf("try-state node=%lx\n", canon_entry((unsigned long)xas.xa_node));
    if (!((unsigned long)xas.xa_node & 3)) {
        for (i = 0; i < (1U << 4); i += (1U << 1))
            print_result("try-canon", 2048 + i, a->__xa_store(&xa, 2048 + i,
                             xa_mk_index(2048 + i), GFP_NOWAIT));
    }
    for (i = 0; i < (1U << 4); i += 3)
        outf("try-probe %u %lx order=%d\n", 2048 + i,
             (unsigned long)a->xa_load(&xa, 2048 + i), a->xa_get_order(&xa, 2048 + i));
    a->xa_destroy(&xa);
}

/* ENOMEM/retry behavior: one-shot allocation failure exercises the drop/retry
 * path; persistent failure exercises the exact errno return.  Lock event order
 * is part of the compared oracle interface.
 */
static void scenario_enomem(struct xarray_api *a)
{
    struct xarray xa;
    unsigned int round;

    for (round = 0; round < 5; round++) {
        xa_init(&xa, 0);
        alloc_fail_mode = 1;
        alloc_fail_at = round + 1;
        print_result("store-retry", round, a->xa_store(&xa, 8192 + round, fake_ptr(700 + round), GFP_KERNEL));
        outf("retry-load %lx\n", canon_entry((unsigned long)a->xa_load(&xa, 8192 + round)));
        a->xa_destroy(&xa);
    }

    alloc_fail_mode = 2;
    alloc_fail_at = 0;
    xa_init(&xa, 0);
    print_result("store-enomem", 0, a->xa_store(&xa, 8192, fake_ptr(750), GFP_KERNEL));
    print_result("store-enomem-nowait", 0, a->xa_store(&xa, 8193, fake_ptr(751), GFP_NOWAIT));
    a->xa_destroy(&xa);
    alloc_fail_mode = 0;
}

/* Workingset-style update callback, private_list state and xa_delete_node. */
static struct list_head shadow_nodes = { &shadow_nodes, &shadow_nodes };
static unsigned long shadow_adds, shadow_dels;

static bool list_empty_local(struct list_head *head) { return head->next == head; }
static void list_add_local(struct list_head *new, struct list_head *head)
{
    new->next = head->next;
    new->prev = head;
    head->next->prev = new;
    head->next = new;
}
static void list_del_init_local(struct list_head *entry)
{
    entry->prev->next = entry->next;
    entry->next->prev = entry->prev;
    entry->next = entry;
    entry->prev = entry;
}
static struct xa_node *first_shadow_node(void)
{
    if (list_empty_local(&shadow_nodes))
        return NULL;
    return (struct xa_node *)((char *)shadow_nodes.next - offsetof(struct xa_node, u.private_list));
}

static void test_update_node(struct xa_node *node)
{
    update_calls++;
    if (node->count && node->count == node->nr_values) {
        if (list_empty_local(&node->u.private_list)) {
            list_add_local(&node->u.private_list, &shadow_nodes);
            shadow_adds++;
        }
    } else {
        if (!list_empty_local(&node->u.private_list)) {
            list_del_init_local(&node->u.private_list);
            shadow_dels++;
        }
    }
}

static void scenario_update_delete(struct xarray_api *a)
{
    struct xarray xa;
    struct xa_state xas;
    struct xa_node *node;
    unsigned int removed = 0;

    shadow_nodes.next = &shadow_nodes;
    shadow_nodes.prev = &shadow_nodes;
    shadow_adds = shadow_dels = update_calls = 0;
    xa_init(&xa, 0);
    xas = mkxas(&xa, 0);
    xas.xa_update = test_update_node;

    do {
        print_result("shadow-store0", 0, a->xas_store(&xas, (void *)xa_mk_value(0)));
        (void)a->__xas_next(&xas);
        print_result("shadow-store1", 1, a->xas_store(&xas, (void *)xa_mk_value(1)));
    } while (a->xas_nomem(&xas, GFP_KERNEL));
    outf("shadow-after-values empty=%d adds=%lu dels=%lu updates=%lu\n",
         list_empty_local(&shadow_nodes), shadow_adds, shadow_dels, update_calls);

    (void)a->__xas_next(&xas);
    print_result("shadow-storeptr", 2, a->xas_store(&xas, fake_ptr(999)));
    outf("shadow-mixed empty=%d adds=%lu dels=%lu\n",
         list_empty_local(&shadow_nodes), shadow_adds, shadow_dels);
    print_result("shadow-storevalue", 2, a->xas_store(&xas, (void *)xa_mk_value(2)));
    outf("shadow-restored empty=%d adds=%lu dels=%lu\n",
         list_empty_local(&shadow_nodes), shadow_adds, shadow_dels);

    while ((node = first_shadow_node()) != NULL) {
        list_del_init_local(&node->u.private_list);
        a->xa_delete_node(node, test_update_node);
        removed++;
    }
    outf("shadow-removed %u empty=%d load0=%lx load1=%lx head=%lx\n", removed,
         list_empty_local(&shadow_nodes), canon_entry((unsigned long)a->xa_load(&xa, 0)),
         canon_entry((unsigned long)a->xa_load(&xa, 1)), canon_entry((unsigned long)xa.xa_head));
    a->xa_destroy(&xa);
}

/* Zero-entry/track-free semantics: NULL loads hide XA_ZERO_ENTRY and the free
 * mark lifecycle is externally observable through allocation searches.
 */
static void scenario_zero_track(struct xarray_api *a)
{
    struct xarray xa;
    uint32_t id = 0;
    struct xa_limit limit = { 0, 10 };

    xa_init(&xa, XA_FLAGS_TRACK_FREE | XA_FLAGS_ZERO_BUSY);
    print_result("zero-store", 4, a->__xa_store(&xa, 4, NULL, GFP_KERNEL));
    outf("zero-load %lx markfree=%u\n", canon_entry((unsigned long)a->xa_load(&xa, 4)),
         a->xa_get_mark(&xa, 4, XA_FREE_MARK));
    print_result("zero-erase", 4, a->xa_erase(&xa, 4));
    a->xa_destroy(&xa);

    xa_init(&xa, XA_FLAGS_ALLOC);
    print_result("alloc-null-store", 6, a->__xa_store(&xa, 6, NULL, GFP_KERNEL));
    outf("alloc-null-load %lx markfree=%u\n", canon_entry((unsigned long)a->xa_load(&xa, 6)),
         a->xa_get_mark(&xa, 6, XA_FREE_MARK));
    outf("alloc-after-null ret=%d\n", a->__xa_alloc(&xa, &id, fake_ptr(900), limit, GFP_KERNEL));
    outf("alloc-after-null id=%u\n", id);
    a->xa_destroy(&xa);
}

/* Deterministic pseudo-random operation battery.  This is not a reimplementation
 * model: both objects execute the same irregular sequence and the complete
 * result text plus extern event stream is compared byte-for-byte.  The index
 * generator deliberately mixes dense, chunked, high, and ULONG_MAX-adjacent
 * keys so root entries, multi-level expansion/shrinkage, sibling entries and
 * boundary wrap arithmetic all appear in one stateful tree.
 */
static unsigned long long lcg_state;
static unsigned long long lcg_next(void)
{
    lcg_state = lcg_state * 6364136223846793005ULL + 1442695040888963407ULL;
    return lcg_state >> 11;
}

static unsigned long random_index(unsigned long long r, unsigned int flavor)
{
    switch (flavor) {
    case 0: return r & 0xff;
    case 1: return r & 0x1fff;
    case 2: return (r & 0x3f) * 64 + ((r >> 8) & 0x3f);
    case 3: return (r & 0xffffff) << (r & 7);
    case 4: return ULONG_MAX - (r & 0xff);
    default: return r & 0xfffff;
    }
}

static void scenario_random_ops(struct xarray_api *a)
{
    struct xarray xa, axa;
    unsigned int step;
    uint32_t id = 0, next = 0;
    struct xa_limit limit;
    void *dst[24];

    lcg_state = 0x78615271a5d3f1ULL;
    xa_init(&xa, 0);
    xa_init(&axa, XA_FLAGS_ALLOC);
    for (step = 0; step < 2400; step++) {
        unsigned long long r = lcg_next();
        unsigned int op = r % 100;
        unsigned long index = random_index(r >> 8, (r >> 4) & 7);
        unsigned long payload_no = (r >> 24) % 4096;
        void *payload = ((r >> 13) & 3) == 0 ? xa_mk_index(payload_no) : fake_ptr(payload_no + 1);

        if (op < 27) {
            print_result("rs", index, a->xa_store(&xa, index, payload, GFP_KERNEL));
        } else if (op < 39) {
            print_result("re", index, a->xa_erase(&xa, index));
        } else if (op < 47) {
            outf("rl %lu %lx\n", index, canon_entry((unsigned long)a->xa_load(&xa, index)));
        } else if (op < 53) {
            print_result("radv", index, a->__xa_store(&xa, index, payload, GFP_KERNEL));
        } else if (op < 58) {
            print_result("rcmp", index, a->__xa_cmpxchg(&xa, index, payload,
                         fake_ptr(payload_no + 2000), GFP_KERNEL));
        } else if (op < 62) {
            outf("rins %lu %d\n", index, a->__xa_insert(&xa, index, payload, GFP_KERNEL));
        } else if (op < 68) {
            xa_mark_t mark = (xa_mark_t)((r >> 19) % 3);
            if ((r >> 21) & 1)
                a->xa_set_mark(&xa, index, mark);
            else
                a->__xa_set_mark(&xa, index, mark);
            outf("rms %lu %u %u\n", index, mark, a->xa_get_mark(&xa, index, mark));
        } else if (op < 73) {
            xa_mark_t mark = (xa_mark_t)((r >> 19) % 3);
            if ((r >> 21) & 1)
                a->xa_clear_mark(&xa, index, mark);
            else
                a->__xa_clear_mark(&xa, index, mark);
            outf("rmc %lu %u %u\n", index, mark, a->xa_get_mark(&xa, index, mark));
        } else if (op < 78) {
            unsigned long at = index & 0xffff;
            void *entry = a->xa_find(&xa, &at, ULONG_MAX, (xa_mark_t)((r >> 17) % 3));
            outf("rf %lu %lu %lx\n", index, at, canon_entry((unsigned long)entry));
        } else if (op < 82) {
            unsigned long at = index & 0xffff;
            void *entry = a->xa_find_after(&xa, &at, ULONG_MAX, (xa_mark_t)((r >> 17) % 3));
            outf("rfa %lu %lu %lx\n", index, at, canon_entry((unsigned long)entry));
        } else if (op < 86) {
            unsigned int n, j;
            memset(dst, 0, sizeof(dst));
            n = a->xa_extract(&xa, dst, index & 0xff, (index & 0xff) + 511, 17,
                              (xa_mark_t)((r >> 17) % 3));
            outf("rx %lu n%u", index, n);
            for (j = 0; j < n && j < 7; j++)
                outf(" %lx", canon_entry((unsigned long)dst[j]));
            outf("\n");
        } else if (op < 91) {
            unsigned int order = (r >> 20) % 7;
            unsigned long base = index & ~((1UL << order) - 1);
            print_result("rmo", base, store_order(a, &xa, base, order, payload, GFP_KERNEL));
            outf("rmoq %lu %d\n", base, a->xa_get_order(&xa, base));
        } else if (op < 95) {
            unsigned long first = index & 0x3fff;
            unsigned long last = first + ((r >> 18) & 0xff);
            print_result("rrange", first, a->xa_store_range(&xa, first, last, payload, GFP_KERNEL));
        } else if (op < 98) {
            int ret;
            limit.min = 0;
            limit.max = 511;
            if ((r >> 22) & 1) {
                ret = a->__xa_alloc(&axa, &id, payload, limit, GFP_KERNEL);
                outf("ra %d id%u\n", ret, id);
            } else {
                ret = a->__xa_alloc_cyclic(&axa, &id, payload, limit, &next, GFP_KERNEL);
                outf("rac %d id%u nx%u fl%x\n", ret, id, next, axa.xa_flags);
            }
        } else {
            unsigned long victim = (r >> 19) & 511;
            print_result("rae", victim, a->xa_erase(&axa, victim));
        }

        if ((step % 601) == 600) {
            unsigned long at = 0;
            unsigned int seen = 0;
            void *entry;
            while ((entry = a->xa_find(&xa, &at, ULONG_MAX, XA_PRESENT)) && seen < 40) {
                outf("rsnap %lu %lx\n", at, canon_entry((unsigned long)entry));
                seen++;
                if (at == ULONG_MAX)
                    break;
                at++;
            }
            outf("rsnap-end seen%u at%lu\n", seen, at);
        }
    }
    a->xa_destroy(&xa);
    a->xa_destroy(&axa);

    /* A failed advanced store leaves xa_alloc nodes on the state; explicit
     * xas_destroy must release exactly that chain. */
    xa_init(&xa, 0);
    {
        struct xa_state xas = mkxas(&xa, 1UL << 24);
        alloc_fail_mode = 2;
        print_result("xdestroy-fail", 0, a->xas_store(&xas, fake_ptr(3000)));
        alloc_fail_mode = 0;
        a->xas_destroy(&xas);
        outf("xdestroy-state alloc=%lx node=%lx\n",
             canon_entry((unsigned long)xas.xa_alloc), canon_entry((unsigned long)xas.xa_node));
    }
    a->xa_destroy(&xa);
}

/* ------------------------------------------------------------------------
 * Differential runner.
 * --------------------------------------------------------------------- */

typedef void (*scenario_fn)(struct xarray_api *a);
static unsigned long long total_checks;
static unsigned long long total_failures;

static int compare_side_data(const char *name)
{
    size_t n0 = nevents[0], n1 = nevents[1];
    size_t n = n0 < n1 ? n0 : n1;
    size_t i;
    int fail = 0;

    total_checks++;
    if (out_overflow[0] != out_overflow[1] || outlen[0] != outlen[1] ||
        memcmp(outbuf[0], outbuf[1], outlen[0] < outlen[1] ? outlen[0] : outlen[1]) != 0) {
        fprintf(stderr, "FAIL %s output oracle_len=%zu rust_len=%zu\n", name, outlen[0], outlen[1]);
        fprintf(stderr, "--- oracle output ---\n%.*s\n--- rust output ---\n%.*s\n",
                (int)outlen[0], outbuf[0], (int)outlen[1], outbuf[1]);
        fail = 1;
    }

    total_checks++;
    if (event_overflow[0] != event_overflow[1] || n0 != n1) {
        fprintf(stderr, "FAIL %s event-count oracle=%zu rust=%zu overflow=%d/%d\n",
                name, n0, n1, event_overflow[0], event_overflow[1]);
        fail = 1;
    } else {
        for (i = 0; i < n; i++) {
            if (events[0][i].kind != events[1][i].kind ||
                events[0][i].a != events[1][i].a ||
                events[0][i].b != events[1][i].b ||
                events[0][i].c != events[1][i].c) {
                fprintf(stderr,
                        "FAIL %s event[%zu] oracle=(%u,%llx,%llx,%llx) rust=(%u,%llx,%llx,%llx)\n",
                        name, i, events[0][i].kind,
                        (unsigned long long)events[0][i].a,
                        (unsigned long long)events[0][i].b,
                        (unsigned long long)events[0][i].c,
                        events[1][i].kind,
                        (unsigned long long)events[1][i].a,
                        (unsigned long long)events[1][i].b,
                        (unsigned long long)events[1][i].c);
                fail = 1;
                break;
            }
        }
    }
    if (fail)
        total_failures++;
    return fail;
}

static void run_pair(const char *name, scenario_fn fn)
{
    int fail;

    alloc_fail_mode = 0;
    alloc_fail_at = 0;
    alloc_seq = 0;
    cur_side = 0;
    reset_side(0);
    fn(&oracle_api);

    alloc_fail_mode = 0;
    alloc_fail_at = 0;
    alloc_seq = 0;
    cur_side = 1;
    reset_side(1);
    fn(&rust_api);

    fail = compare_side_data(name);
    printf("%s %s events=%zu/%zu output=%zu/%zu\n", fail ? "FAIL" : "PASS", name,
           nevents[0], nevents[1], outlen[0], outlen[1]);
}

int main(void)
{
    observation_count = 0;
    if ((unsigned long)&__preempt_count == 0) {
        fprintf(stderr, "invalid preempt-count storage\n");
        return 2;
    }

    run_pair("basic", scenario_basic);
    run_pair("marks", scenario_marks);
    run_pair("alloc", scenario_alloc);
    run_pair("multi", scenario_multi);
    run_pair("iteration", scenario_iteration);
    run_pair("ranges-splits", scenario_ranges_splits);
    run_pair("enomem", scenario_enomem);
    run_pair("update-delete", scenario_update_delete);
    run_pair("zero-track", scenario_zero_track);
    run_pair("random-ops", scenario_random_ops);

    printf("EVENT_KIND_COUNTS lock=%llu unlock=%llu alloc=%llu call_rcu=%llu rcu_free=%llu find_next_bit=%llu bitmap_clear=%llu preempt_thunk=%llu\n",
           event_kind_counts[0][EV_LOCK], event_kind_counts[0][EV_UNLOCK],
           event_kind_counts[0][EV_ALLOC], event_kind_counts[0][EV_CALL_RCU],
           event_kind_counts[0][EV_RCU_FREE], event_kind_counts[0][EV_FIND_NEXT_BIT],
           event_kind_counts[0][EV_BITMAP_CLEAR], event_kind_counts[0][EV_PREEMPT_THUNK]);
    printf("DIFFERENTIAL_RESULT checks=%llu failures=%llu observations=%llu\n",
           total_checks, total_failures, observation_count);
    return total_failures ? 1 : 0;
}
