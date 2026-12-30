// SPDX-License-Identifier: GPL-2.0
/* Host differential harness for Linux lib/idr.c oracle vs genuine Rust.
 * Validation-only; not part of the kernel build.
 *
 * Composition decision: the two idr objects under test share one realistic
 * extern provider population: the current integrated genuine Rust xarray
 * object plus the integrated radix-tree compatibility objects.  This mirrors
 * the kernel composition being validated (idr now calls the genuine Rust
 * xarray, not an xarray oracle).  The provider is deliberately shared by both
 * sides; the differential claim is idr-oracle-machine-code versus
 * idr-Rust-machine-code.  Linux 7.3.7 TEST_IDA in the boot population then
 * validates the integrated composition end to end.
 *
 * Target references to the high-level radix/xarray API are wrapped by the
 * linker so call arguments, results, iterator state, allocation retry flow,
 * locking, bit scans, kmalloc cache type/bucket identity, kfree(NULL)
 * behavior, and allocation failure events are part of the compared streams.
 * Internal provider object identities are
 * canonicalized; controlled payload pointers and integer/error encodings are
 * exact.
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
struct radix_tree_iter {
    unsigned long index;
    unsigned long next_index;
    unsigned long tags;
    struct xa_node *node;
};
struct idr {
    struct xarray idr_rt;
    unsigned int idr_base;
    unsigned int idr_next;
};
struct ida {
    struct xarray xa;
};
struct ida_bitmap {
    unsigned long bitmap[16];
};
/* local_lock_t is zero-sized in this configuration, so radix_tree_preload's
 * nr member is at byte zero and nodes at byte eight.  The integrated support
 * object owns this sixteen-byte per-cpu-template variable.
 */
struct radix_tree_preload {
    unsigned int nr;
    unsigned int pad;
    struct xa_node *nodes;
};

_Static_assert(sizeof(struct xarray) == 16, "xarray size");
_Static_assert(offsetof(struct xarray, xa_head) == 8, "xa_head offset");
_Static_assert(sizeof(struct xa_node) == 576, "xa_node size");
_Static_assert(offsetof(struct xa_node, u) == 24, "node union offset");
_Static_assert(offsetof(struct xa_node, slots) == 40, "node slots offset");
_Static_assert(offsetof(struct xa_node, m) == 552, "node marks offset");
_Static_assert(sizeof(struct xa_state) == 56, "xa_state size");
_Static_assert(offsetof(struct xa_state, xa_node) == 24, "xas node offset");
_Static_assert(sizeof(struct radix_tree_iter) == 32, "iter size");
_Static_assert(sizeof(struct idr) == 24, "idr size");
_Static_assert(offsetof(struct idr, idr_base) == 16, "idr base offset");
_Static_assert(sizeof(struct ida_bitmap) == 128, "ida bitmap size");
_Static_assert(sizeof(struct radix_tree_preload) == 16, "preload size");

#define BITS_PER_XA_VALUE 63UL
#define IDA_BITMAP_BITS 1024UL
#define XA_FREE_MARK 0U
#define XA_PRESENT 8U
#define XA_LOCK_IRQ_FLAG 1U
#define XA_FLAGS_TRACK_FREE 4U
#define ROOT_TAG_SHIFT 24U
#define ROOT_IS_IDR 4U
#define IDR_RT_MARKER (ROOT_IS_IDR | (1U << ROOT_TAG_SHIFT))
#define IDA_INIT_FLAGS (XA_LOCK_IRQ_FLAG | XA_FLAGS_TRACK_FREE | (1U << ROOT_TAG_SHIFT))
#define GFP_KERNEL 3264U
#define GFP_NOWAIT 10240U
#define __GFP_ZERO (1U << 8)
#define __GFP_DIRECT_RECLAIM (1U << 10)
#define ENOMEM 12
#define ENOSPC 28
#define EINVAL 22
#define ENOENT 2

#define PAYLOAD_LOW 0x200000UL
#define PAYLOAD_HIGH 0x300000UL

/* ------------------------------------------------------------------------
 * Output/event capture.
 * --------------------------------------------------------------------- */

enum {
    EV_LOCK = 1,
    EV_UNLOCK,
    EV_ALLOC,
    EV_KFREE,
    EV_NODE_FREE,
    EV_CALL_RCU,
    EV_BITSCAN,
    EV_BITMAP_CLEAR,
    EV_PREEMPT_THUNK,
    EV_W_IDR_GET_FREE,
    EV_W_IDR_GET_FREE_RET,
    EV_W_ITER_REPLACE,
    EV_W_ITER_TAG_CLEAR,
    EV_W_DELETE_ITEM,
    EV_W_LOOKUP,
    EV_W_NEXT_CHUNK,
    EV_W_NEXT_CHUNK_RET,
    EV_W_RT_LOOKUP,
    EV_W_RT_REPLACE,
    EV_W_TAG_GET,
    EV_W_XA_FIND,
    EV_W_XA_FIND_RET,
    EV_W_XAS_LOAD,
    EV_W_XAS_STORE,
    EV_W_XAS_STORE_RET,
    EV_W_XAS_FIND,
    EV_W_XAS_FIND_RET,
    EV_W_XAS_FIND_MARKED,
    EV_W_XAS_FIND_MARKED_RET,
    EV_W_XAS_NOMEM,
    EV_W_XAS_MARK,
    EV_KIND_MAX
};

struct event {
    uint32_t kind;
    uint64_t a, b, c;
};

#define MAX_EVENTS 524288
#define OUT_SIZE (1536 * 1024)
static struct event events[2][MAX_EVENTS];
static size_t nevents[2];
static int event_overflow[2];
static int cur_side;
static int capture_enabled = 1;
static unsigned long long event_kind_counts[2][EV_KIND_MAX];
static char outbuf[2][OUT_SIZE];
static size_t outlen[2];
static int out_overflow[2];
static unsigned long long observation_count;
static unsigned long long total_event_count;

static void event_log(uint32_t kind, uint64_t a, uint64_t b, uint64_t c)
{
    size_t n;
    if (!capture_enabled)
        return;
    n = nevents[cur_side];
    if (n < MAX_EVENTS) {
        events[cur_side][n].kind = kind;
        events[cur_side][n].a = a;
        events[cur_side][n].b = b;
        events[cur_side][n].c = c;
    } else {
        event_overflow[cur_side] = 1;
    }
    nevents[cur_side]++;
    if (kind < EV_KIND_MAX)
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
                  OUT_SIZE - outlen[cur_side], fmt, ap);
    va_end(ap);
    if (n < 0 || outlen[cur_side] + (size_t)n >= OUT_SIZE) {
        out_overflow[cur_side] = 1;
        return;
    }
    outlen[cur_side] += (size_t)n;
    if (cur_side == 0)
        observation_count++;
}

/* ------------------------------------------------------------------------
 * Allocation identity canonicalization.  Payload constants remain exact.
 * --------------------------------------------------------------------- */

#define ALLOC_MAP_SIZE 65536
#define HOST_MAP_SIZE 8192
struct alloc_rec {
    void *ptr;
    size_t size;
    unsigned long seq;
    unsigned int kind;
};
static struct alloc_rec alloc_map[ALLOC_MAP_SIZE];
static unsigned int alloc_map_len;
static void *host_map_ptr[HOST_MAP_SIZE];
static unsigned long host_map_seq[HOST_MAP_SIZE];
static unsigned int host_map_len;
static unsigned long alloc_seq;
static unsigned long alloc_fail_at;
static int alloc_fail_mode; /* 0 never, 1 once at ordinal, 2 always */
/* Zero for non-kmalloc-cache allocations.  For __kmalloc_cache_noprof this is
 * 1 + type * 14 + bucket and is carried in bits 32..39 of the allocation
 * event's first word, preserving the allocation ordinal in the low bits.
 */
static unsigned int alloc_cache_tag;

static unsigned long canon_value(unsigned long value)
{
    unsigned int i;
    if (value == 0 || value < 0x10000UL || value >= (unsigned long)-4096UL)
        return value;
    if (value >= PAYLOAD_LOW && value < PAYLOAD_HIGH)
        return value;
    for (i = 0; i < alloc_map_len; i++) {
        unsigned long base = (unsigned long)alloc_map[i].ptr;
        unsigned long end = base + alloc_map[i].size;
        if (value >= base && value < end) {
            return 0xca00000000000000UL + alloc_map[i].seq * 0x10000UL +
                   (value - base);
        }
    }
    for (i = 0; i < host_map_len; i++) {
        if ((unsigned long)host_map_ptr[i] == value)
            return 0xcb00000000000000UL + host_map_seq[i] * 0x1000UL;
    }
    if (host_map_len < HOST_MAP_SIZE) {
        host_map_ptr[host_map_len] = (void *)value;
        host_map_seq[host_map_len] = host_map_len + 1;
        host_map_len++;
        return 0xcb00000000000000UL + host_map_seq[host_map_len - 1] * 0x1000UL;
    }
    return value;
}

static void alloc_map_record(void *ptr, size_t size, unsigned long seq, unsigned int kind)
{
    unsigned int i;
    /* glibc legitimately recycles freed host addresses.  The allocation
     * ordinal is the semantic identity, so a reused address must be rebound
     * to the newest ordinal rather than canonizing to a stale earlier one.
     */
    for (i = 0; i < alloc_map_len; i++) {
        if (alloc_map[i].ptr == ptr) {
            alloc_map[i].size = size;
            alloc_map[i].seq = seq;
            alloc_map[i].kind = kind;
            return;
        }
    }
    if (alloc_map_len < ALLOC_MAP_SIZE) {
        alloc_map[alloc_map_len].ptr = ptr;
        alloc_map[alloc_map_len].size = size;
        alloc_map[alloc_map_len].seq = seq;
        alloc_map[alloc_map_len].kind = kind;
        alloc_map_len++;
    }
}

static bool allocation_should_fail(unsigned long seq)
{
    if (alloc_fail_mode == 2)
        return true;
    return alloc_fail_mode == 1 && seq == alloc_fail_at;
}

static void *model_alloc(size_t size, gfp_t gfp, unsigned int kind)
{
    bool fail;
    void *ptr;

    alloc_seq++;
    fail = allocation_should_fail(alloc_seq);
    event_log(EV_ALLOC,
              alloc_seq | ((uint64_t)alloc_cache_tag << 32),
              ((uint64_t)kind << 32) | gfp, size);
    if (fail)
        return NULL;
    ptr = calloc(1, size);
    if (!ptr) {
        fprintf(stderr, "host calloc failed\n");
        exit(2);
    }
    alloc_map_record(ptr, size, alloc_seq, kind);
    return ptr;
}

static void model_free(void *ptr, uint64_t kind)
{
    event_log(kind, canon_value((unsigned long)ptr), 0, 0);
    free(ptr);
}

/* ------------------------------------------------------------------------
 * Low-level execution environment required by the provider objects.
 * --------------------------------------------------------------------- */

unsigned long __preempt_count;

void preempt_schedule_model(void)
{
    event_log(EV_PREEMPT_THUNK, __preempt_count, 0, 0);
}

/* The real x86 thunk preserves all integer caller-saved registers. */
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

void *kmem_cache_alloc_lru_noprof(void *cache, void *lru, gfp_t gfp)
{
    struct xa_node *node = model_alloc(sizeof(struct xa_node), gfp, 1);
    (void)cache;
    (void)lru;
    if (node) {
        node->u.private_list.next = &node->u.private_list;
        node->u.private_list.prev = &node->u.private_list;
    }
    return node;
}

void call_rcu(struct callback_head *head, void (*func)(struct callback_head *head))
{
    event_log(EV_CALL_RCU, canon_value((unsigned long)head), 0, 0);
    func(head);
}

static unsigned long scan_bits(const unsigned long *addr, unsigned long size,
                               unsigned long offset, bool zero)
{
    unsigned long bit;
    for (bit = offset; bit < size; bit++) {
        bool set = !!(addr[bit / 64] & (1UL << (bit & 63)));
        if (set != zero)
            return bit;
    }
    return size;
}

unsigned long _find_next_bit(const unsigned long *addr, unsigned long size, unsigned long offset)
{
    event_log(EV_BITSCAN, 0, size, offset);
    return scan_bits(addr, size, offset, false);
}
unsigned long _find_next_zero_bit(const unsigned long *addr, unsigned long size, unsigned long offset)
{
    event_log(EV_BITSCAN, 1, size, offset);
    return scan_bits(addr, size, offset, true);
}
unsigned long _find_first_bit(const unsigned long *addr, unsigned long size)
{
    event_log(EV_BITSCAN, 2, size, 0);
    return scan_bits(addr, size, 0, false);
}
unsigned long _find_first_zero_bit(const unsigned long *addr, unsigned long size)
{
    event_log(EV_BITSCAN, 3, size, 0);
    return scan_bits(addr, size, 0, true);
}

void __bitmap_clear(unsigned long *map, unsigned int start, int len)
{
    int i;
    event_log(EV_BITMAP_CLEAR, start, len, 0);
    for (i = 0; i < len; i++) {
        unsigned int bit = start + (unsigned int)i;
        map[bit / 64] &= ~(1UL << (bit & 63));
    }
}

/* kmalloc buckets and IDA bitmap allocation.  Distinct host cookies let the
 * event stream compare the exact type/bucket identity selected by each target,
 * not merely the size/gfp/ordinal of the consequent allocation.
 */
static int kmalloc_cache_cookies[2][14];
void *kmalloc_caches[2][14];
void *__kmalloc_cache_noprof(void *cache, gfp_t gfp, size_t size)
{
    unsigned int tag = 255;
    unsigned int type;
    unsigned int bucket;
    void *ptr;

    for (type = 0; type < 2; type++) {
        for (bucket = 0; bucket < 14; bucket++) {
            if (cache == kmalloc_caches[type][bucket])
                tag = 1 + type * 14 + bucket;
        }
    }
    alloc_cache_tag = tag;
    ptr = model_alloc(size, gfp, 2);
    alloc_cache_tag = 0;
    return ptr;
}
void kfree(const void *ptr)
{
    model_free((void *)ptr, EV_KFREE);
}

/* Provider migration-environment helpers.  Only primitive semantics are
 * modeled; all xarray/idr algorithmic behavior remains in the linked objects.
 */
extern struct radix_tree_preload radix_tree_preloads;
extern void *radix_tree_node_cachep;
static int cache_cookie;

void *rust_helper_rt_preload_this_cpu(void) { return &radix_tree_preloads; }
void *rust_helper_rt_preload_per_cpu(unsigned int cpu) { (void)cpu; return &radix_tree_preloads; }
void rust_helper_rt_local_lock_preloads(void) { event_log(EV_LOCK, 8, 0, 0); }
void rust_helper_rt_local_unlock_preloads(void) { event_log(EV_UNLOCK, 8, 0, 0); }

void *rust_helper_rt_kmem_cache_alloc(gfp_t gfp)
{
    struct xa_node *node = model_alloc(sizeof(struct xa_node), gfp, 1);
    if (node) {
        node->u.private_list.next = &node->u.private_list;
        node->u.private_list.prev = &node->u.private_list;
    }
    return node;
}
void *rust_helper_rt_kmem_cache_alloc_nowarn(gfp_t gfp)
{
    return rust_helper_rt_kmem_cache_alloc(gfp | (1U << 9));
}
void rust_helper_rt_kmem_cache_free(void *node) { model_free(node, EV_NODE_FREE); }
void rust_helper_rt_call_rcu(struct callback_head *head, void *func)
{
    void (*f)(struct callback_head *) = (void (*)(struct callback_head *))func;
    event_log(EV_CALL_RCU, canon_value((unsigned long)head), 1, 0);
    f(head);
}
bool rust_helper_rt_in_interrupt(void) { return false; }
void rust_helper_rt_kmemleak_update(void *ptr) { (void)ptr; }
void rust_helper_rt_bug(void) { fprintf(stderr, "provider BUG path\n"); abort(); }
void rust_helper_rt_warn_on_once(void) { /* CONFIG_BUG is disabled. */ }
void *rust_helper_rt_node_container_of_rcu(struct callback_head *head)
{
    return (char *)head - offsetof(struct xa_node, u);
}
void rust_helper_rt_init_list_head_private(void *node)
{
    struct xa_node *n = node;
    n->u.private_list.next = &n->u.private_list;
    n->u.private_list.prev = &n->u.private_list;
}
int rust_helper_rt_list_empty_private(void *node)
{
    struct xa_node *n = node;
    return n->u.private_list.next == &n->u.private_list;
}
void rust_helper_rt_create_node_cachep(void *ctor)
{
    (void)ctor;
    radix_tree_node_cachep = &cache_cookie;
}
int rust_helper_rt_cpuhp_setup_state_nocalls(int state, const char *name, void *startup, void *teardown)
{
    (void)state; (void)name; (void)startup; (void)teardown;
    return 0;
}
bool rust_helper_xa_gfpflags_allow_blocking(gfp_t gfp)
{
    return (gfp & __GFP_DIRECT_RECLAIM) != 0;
}
void *rust_helper_xa_rcu_dereference_raw(void **p)
{
    return *(void * volatile *)p;
}
void rust_helper_xa_rcu_assign_pointer(void **p, void *v)
{
    __asm__ volatile("" ::: "memory");
    *(void * volatile *)p = v;
}

/* KUnit/Rust panicking symbols are reachable only from unused embedded legacy
 * provider tests or contract-violating paths.  Define them as hard stops so
 * the production objects link without according those paths silent behavior.
 */
static void stub_never(const char *name)
{
    fprintf(stderr, "unexpected provider test/panic symbol: %s\n", name);
    abort();
}
#define STUB_NEVER(name) void name(void) { stub_never(#name); }
void __kunit_abort(void) { stub_never("__kunit_abort"); }
void __kunit_do_failed_assertion(void) { stub_never("__kunit_do_failed_assertion"); }
void kunit_unary_assert_format(void) { stub_never("kunit_unary_assert_format"); }
void *rust_helper_kunit_get_current_test(void) { return NULL; }
STUB_NEVER(_RINvNtCswlyc3tH5YD_6kernel5kunit17is_test_result_okuEB4_)
STUB_NEVER(_RNvNtCs5dnbVkmSfSX_4core9panicking18panic_bounds_check)
STUB_NEVER(_RNvNtCs5dnbVkmSfSX_4core9panicking19assert_failed_inner)
STUB_NEVER(_RNvNtCswlyc3tH5YD_6kernel5kunit3err)
STUB_NEVER(_RNvNtNtCs5dnbVkmSfSX_4core9panicking11panic_const24panic_const_add_overflow)
STUB_NEVER(_RNvNtNtCs5dnbVkmSfSX_4core9panicking11panic_const24panic_const_mul_overflow)
STUB_NEVER(_RNvNtNtCs5dnbVkmSfSX_4core9panicking11panic_const24panic_const_shl_overflow)
STUB_NEVER(_RNvNtNtCs5dnbVkmSfSX_4core9panicking11panic_const24panic_const_shr_overflow)
STUB_NEVER(_RNvNtNtCs5dnbVkmSfSX_4core9panicking11panic_const24panic_const_sub_overflow)
STUB_NEVER(_RNvXNtNtNtCs5dnbVkmSfSX_4core4iter6traits10exact_sizeQNtNtNtB8_3ops11index_range10IndexRangeNtB2_17ExactSizeIterator3lenB8_)
STUB_NEVER(_RNvXs6_NtCswlyc3tH5YD_6kernel3fmtINtB5_7AdapterRlENtNtCs5dnbVkmSfSX_4core3fmt7Display3fmtB7_)
STUB_NEVER(_RNvXs6_NtCswlyc3tH5YD_6kernel3fmtINtB5_7AdapterRReENtNtCs5dnbVkmSfSX_4core3fmt7Display3fmtB7_)
STUB_NEVER(_RNvXs6_NtCswlyc3tH5YD_6kernel3fmtINtB5_7AdapterRRNtNtNtCs5dnbVkmSfSX_4core3ffi5c_str4CStrENtNtBR_3fmt7Display3fmtB7_)
STUB_NEVER(_RNvXs9_NtNtNtCs5dnbVkmSfSX_4core3fmt3num3implNtB9_7Display3fmt)
STUB_NEVER(_RNvXsv_NtNtCs5dnbVkmSfSX_4core3fmt3numlNtB7_8LowerHex3fmt)
STUB_NEVER(_RNvXsx_NtNtCs5dnbVkmSfSX_4core3fmt3numlNtB7_8UpperHex3fmt)

/* ------------------------------------------------------------------------
 * Wrapped high-level provider API used by the two idr objects.
 * --------------------------------------------------------------------- */

void **__real_idr_get_free(struct xarray *, struct radix_tree_iter *, gfp_t, unsigned long);
void __real_radix_tree_iter_replace(struct xarray *, const struct radix_tree_iter *, void **, void *);
void __real_radix_tree_iter_tag_clear(struct xarray *, const struct radix_tree_iter *, unsigned int);
void *__real_radix_tree_delete_item(struct xarray *, unsigned long, void *);
void *__real_radix_tree_lookup(const struct xarray *, unsigned long);
void **__real_radix_tree_next_chunk(const struct xarray *, struct radix_tree_iter *, unsigned int);
void *__real___radix_tree_lookup(const struct xarray *, unsigned long, struct xa_node **, void ***);
void __real___radix_tree_replace(struct xarray *, struct xa_node *, void **, void *);
int __real_radix_tree_tag_get(const struct xarray *, unsigned long, unsigned int);
void *__real_xa_find(struct xarray *, unsigned long *, unsigned long, xa_mark_t);
void *__real_xas_load(struct xa_state *);
void *__real_xas_store(struct xa_state *, void *);
void *__real_xas_find(struct xa_state *, unsigned long);
void *__real_xas_find_marked(struct xa_state *, unsigned long, xa_mark_t);
bool __real_xas_nomem(struct xa_state *, gfp_t);
void __real_xas_set_mark(struct xa_state *, xa_mark_t);
void __real_xas_clear_mark(struct xa_state *, xa_mark_t);

void **__wrap_idr_get_free(struct xarray *root, struct radix_tree_iter *iter, gfp_t gfp, unsigned long max)
{
    unsigned long start = iter->next_index;
    void **ret = __real_idr_get_free(root, iter, gfp, max);
    event_log(EV_W_IDR_GET_FREE, start, max, gfp);
    event_log(EV_W_IDR_GET_FREE_RET, canon_value((unsigned long)ret), iter->index, iter->next_index);
    return ret;
}
void __wrap_radix_tree_iter_replace(struct xarray *root, const struct radix_tree_iter *iter, void **slot, void *entry)
{
    (void)root;
    event_log(EV_W_ITER_REPLACE, iter->index, canon_value((unsigned long)slot), canon_value((unsigned long)entry));
    __real_radix_tree_iter_replace(root, iter, slot, entry);
}
void __wrap_radix_tree_iter_tag_clear(struct xarray *root, const struct radix_tree_iter *iter, unsigned int tag)
{
    (void)root;
    event_log(EV_W_ITER_TAG_CLEAR, iter->index, tag, 0);
    __real_radix_tree_iter_tag_clear(root, iter, tag);
}
void *__wrap_radix_tree_delete_item(struct xarray *root, unsigned long index, void *item)
{
    void *ret = __real_radix_tree_delete_item(root, index, item);
    event_log(EV_W_DELETE_ITEM, index, canon_value((unsigned long)item), canon_value((unsigned long)ret));
    return ret;
}
void *__wrap_radix_tree_lookup(const struct xarray *root, unsigned long index)
{
    void *ret = __real_radix_tree_lookup(root, index);
    event_log(EV_W_LOOKUP, index, canon_value((unsigned long)ret), 0);
    return ret;
}
void **__wrap_radix_tree_next_chunk(const struct xarray *root, struct radix_tree_iter *iter, unsigned int flags)
{
    unsigned long before_index = iter->index;
    unsigned long before_next = iter->next_index;
    void **ret = __real_radix_tree_next_chunk(root, iter, flags);
    event_log(EV_W_NEXT_CHUNK, before_index, before_next, flags);
    event_log(EV_W_NEXT_CHUNK_RET, canon_value((unsigned long)ret), iter->index, iter->next_index);
    return ret;
}
void *__wrap___radix_tree_lookup(const struct xarray *root, unsigned long index, struct xa_node **nodep, void ***slotp)
{
    void *ret = __real___radix_tree_lookup(root, index, nodep, slotp);
    event_log(EV_W_RT_LOOKUP, index, canon_value((unsigned long)ret), canon_value((unsigned long)*slotp));
    return ret;
}
void __wrap___radix_tree_replace(struct xarray *root, struct xa_node *node, void **slot, void *entry)
{
    event_log(EV_W_RT_REPLACE, canon_value((unsigned long)node), canon_value((unsigned long)slot), canon_value((unsigned long)entry));
    __real___radix_tree_replace(root, node, slot, entry);
}
int __wrap_radix_tree_tag_get(const struct xarray *root, unsigned long index, unsigned int tag)
{
    int ret = __real_radix_tree_tag_get(root, index, tag);
    event_log(EV_W_TAG_GET, index, tag, (uint32_t)ret);
    return ret;
}
void *__wrap_xa_find(struct xarray *xa, unsigned long *indexp, unsigned long max, xa_mark_t filter)
{
    unsigned long before = *indexp;
    void *ret = __real_xa_find(xa, indexp, max, filter);
    event_log(EV_W_XA_FIND, before, max, filter);
    event_log(EV_W_XA_FIND_RET, canon_value((unsigned long)ret), *indexp, 0);
    return ret;
}
void *__wrap_xas_load(struct xa_state *xas)
{
    unsigned long before = xas->xa_index;
    void *ret = __real_xas_load(xas);
    event_log(EV_W_XAS_LOAD, before, canon_value((unsigned long)ret), canon_value((unsigned long)xas->xa_node));
    return ret;
}
void *__wrap_xas_store(struct xa_state *xas, void *entry)
{
    unsigned long before = xas->xa_index;
    void *ret = __real_xas_store(xas, entry);
    event_log(EV_W_XAS_STORE, before, canon_value((unsigned long)entry), 0);
    event_log(EV_W_XAS_STORE_RET, canon_value((unsigned long)ret), canon_value((unsigned long)xas->xa_node), xas->xa_index);
    return ret;
}
void *__wrap_xas_find(struct xa_state *xas, unsigned long max)
{
    unsigned long before = xas->xa_index;
    void *ret = __real_xas_find(xas, max);
    event_log(EV_W_XAS_FIND, before, max, 0);
    event_log(EV_W_XAS_FIND_RET, canon_value((unsigned long)ret), xas->xa_index, canon_value((unsigned long)xas->xa_node));
    return ret;
}
void *__wrap_xas_find_marked(struct xa_state *xas, unsigned long max, xa_mark_t mark)
{
    unsigned long before = xas->xa_index;
    void *ret = __real_xas_find_marked(xas, max, mark);
    event_log(EV_W_XAS_FIND_MARKED, before, max, mark);
    event_log(EV_W_XAS_FIND_MARKED_RET, canon_value((unsigned long)ret), xas->xa_index, canon_value((unsigned long)xas->xa_node));
    return ret;
}
bool __wrap_xas_nomem(struct xa_state *xas, gfp_t gfp)
{
    bool ret = __real_xas_nomem(xas, gfp);
    event_log(EV_W_XAS_NOMEM, gfp, ret, canon_value((unsigned long)xas->xa_node));
    return ret;
}
void __wrap_xas_set_mark(struct xa_state *xas, xa_mark_t mark)
{
    event_log(EV_W_XAS_MARK, xas->xa_index, mark, 1);
    __real_xas_set_mark(xas, mark);
}
void __wrap_xas_clear_mark(struct xa_state *xas, xa_mark_t mark)
{
    event_log(EV_W_XAS_MARK, xas->xa_index, mark, 0);
    __real_xas_clear_mark(xas, mark);
}

/* ------------------------------------------------------------------------
 * Target object interfaces and scenario machinery.
 * --------------------------------------------------------------------- */

#define DECLARE_IDR_API(P) \
    int P##idr_alloc_u32(struct idr *, void *, uint32_t *, unsigned long, gfp_t); \
    int P##idr_alloc(struct idr *, void *, int, int, gfp_t); \
    int P##idr_alloc_cyclic(struct idr *, void *, int, int, gfp_t); \
    void *P##idr_remove(struct idr *, unsigned long); \
    void *P##idr_find(const struct idr *, unsigned long); \
    int P##idr_for_each(const struct idr *, int (*)(int, void *, void *), void *); \
    void *P##idr_get_next(struct idr *, int *); \
    void *P##idr_get_next_ul(struct idr *, unsigned long *); \
    void *P##idr_replace(struct idr *, void *, unsigned long); \
    int P##ida_alloc_range(struct ida *, unsigned int, unsigned int, gfp_t); \
    int P##ida_find_first_range(struct ida *, unsigned int, unsigned int); \
    void P##ida_free(struct ida *, unsigned int); \
    void P##ida_destroy(struct ida *)

DECLARE_IDR_API();
DECLARE_IDR_API(oracle_);

struct idr_api {
    int (*idr_alloc_u32)(struct idr *, void *, uint32_t *, unsigned long, gfp_t);
    int (*idr_alloc)(struct idr *, void *, int, int, gfp_t);
    int (*idr_alloc_cyclic)(struct idr *, void *, int, int, gfp_t);
    void *(*idr_remove)(struct idr *, unsigned long);
    void *(*idr_find)(const struct idr *, unsigned long);
    int (*idr_for_each)(const struct idr *, int (*)(int, void *, void *), void *);
    void *(*idr_get_next)(struct idr *, int *);
    void *(*idr_get_next_ul)(struct idr *, unsigned long *);
    void *(*idr_replace)(struct idr *, void *, unsigned long);
    int (*ida_alloc_range)(struct ida *, unsigned int, unsigned int, gfp_t);
    int (*ida_find_first_range)(struct ida *, unsigned int, unsigned int);
    void (*ida_free)(struct ida *, unsigned int);
    void (*ida_destroy)(struct ida *);
};

#define INIT_IDR_API(P) { \
    .idr_alloc_u32 = P##idr_alloc_u32, .idr_alloc = P##idr_alloc, \
    .idr_alloc_cyclic = P##idr_alloc_cyclic, .idr_remove = P##idr_remove, \
    .idr_find = P##idr_find, .idr_for_each = P##idr_for_each, \
    .idr_get_next = P##idr_get_next, .idr_get_next_ul = P##idr_get_next_ul, \
    .idr_replace = P##idr_replace, .ida_alloc_range = P##ida_alloc_range, \
    .ida_find_first_range = P##ida_find_first_range, .ida_free = P##ida_free, \
    .ida_destroy = P##ida_destroy, \
}

static struct idr_api rust_api = INIT_IDR_API();
static struct idr_api oracle_api = INIT_IDR_API(oracle_);

/* Provider cleanup/initialization entry points not under test. */
void idr_destroy(struct idr *);
void idr_preload(gfp_t);

static void idr_init_base_host(struct idr *idr, unsigned int base)
{
    memset(idr, 0, sizeof(*idr));
    idr->idr_rt.xa_flags = IDR_RT_MARKER;
    idr->idr_base = base;
    idr->idr_next = 0;
}
static void ida_init_host(struct ida *ida)
{
    memset(ida, 0, sizeof(*ida));
    ida->xa.xa_flags = IDA_INIT_FLAGS;
}
static void *payload(unsigned int n)
{
    return (void *)(PAYLOAD_LOW + ((unsigned long)n << 4));
}

static void reset_side(int side)
{
    (void)side;
    nevents[cur_side] = 0;
    event_overflow[cur_side] = 0;
    memset(event_kind_counts[cur_side], 0, sizeof(event_kind_counts[cur_side]));
    outlen[cur_side] = 0;
    out_overflow[cur_side] = 0;
    outbuf[cur_side][0] = 0;
    alloc_map_len = 0;
    host_map_len = 0;
    alloc_seq = 0;
}

static void cleanup_preloads(void)
{
    capture_enabled = 0;
    while (radix_tree_preloads.nr) {
        struct xa_node *node = radix_tree_preloads.nodes;
        radix_tree_preloads.nodes = node->parent;
        radix_tree_preloads.nr--;
        free(node);
    }
    capture_enabled = 1;
}

typedef void (*scenario_fn)(struct idr_api *);

static bool compare_events(void)
{
    if (nevents[0] != nevents[1])
        return false;
    if (nevents[0] > MAX_EVENTS)
        return false;
    return memcmp(events[0], events[1], nevents[0] * sizeof(events[0][0])) == 0;
}

static bool run_case(const char *name, scenario_fn fn, int fail_mode, unsigned long fail_at)
{
    bool ok;
    cur_side = 0;
    alloc_fail_mode = fail_mode;
    alloc_fail_at = fail_at;
    reset_side(0);
    fn(&oracle_api);
    cleanup_preloads();

    cur_side = 1;
    alloc_fail_mode = fail_mode;
    alloc_fail_at = fail_at;
    reset_side(1);
    fn(&rust_api);
    cleanup_preloads();
    cur_side = 0;

    ok = !out_overflow[0] && !out_overflow[1] && !event_overflow[0] && !event_overflow[1] &&
         outlen[0] == outlen[1] && memcmp(outbuf[0], outbuf[1], outlen[0]) == 0 &&
         compare_events();
    printf("%-34s %s observations=%llu events=%zu/%zu\n", name, ok ? "PASS" : "FAIL",
           observation_count, nevents[0], nevents[1]);
    total_event_count += nevents[0] + nevents[1];
    if (!ok) {
        fprintf(stderr, "case %s failed: outlen=%zu/%zu events=%zu/%zu overflow=%d/%d/%d/%d\n",
                name, outlen[0], outlen[1], nevents[0], nevents[1],
                out_overflow[0], out_overflow[1], event_overflow[0], event_overflow[1]);
        if (outlen[0] != outlen[1] || memcmp(outbuf[0], outbuf[1], outlen[0] < outlen[1] ? outlen[0] : outlen[1]) != 0) {
            fprintf(stderr, "--- oracle output ---\n%.*s\n--- rust output ---\n%.*s\n",
                    (int)outlen[0], outbuf[0], (int)outlen[1], outbuf[1]);
        } else {
            size_t i, n = nevents[0] < nevents[1] ? nevents[0] : nevents[1];
            for (i = 0; i < n; i++) {
                if (memcmp(&events[0][i], &events[1][i], sizeof(events[0][0])) != 0) {
                    size_t lo = i >= 10 ? i - 10 : 0;
                    size_t hi = i + 12 < n ? i + 12 : n;
                    size_t j;
                    fprintf(stderr, "first event diff at %zu: o(k%u,%lx,%lx,%lx) r(k%u,%lx,%lx,%lx)\n", i,
                            events[0][i].kind, events[0][i].a, events[0][i].b, events[0][i].c,
                            events[1][i].kind, events[1][i].a, events[1][i].b, events[1][i].c);
                    for (j = lo; j < hi; j++) {
                        fprintf(stderr, "ev%zu o(k%u,%lx,%lx,%lx) r(k%u,%lx,%lx,%lx)\n", j,
                                events[0][j].kind, events[0][j].a, events[0][j].b, events[0][j].c,
                                events[1][j].kind, events[1][j].a, events[1][j].b, events[1][j].c);
                    }
                    break;
                }
            }
        }
    }
    observation_count = 0;
    return ok;
}

/* ------------------------------------------------------------------------
 * IDR scenarios.
 * --------------------------------------------------------------------- */

static int next_permutation(int *a, int n)
{
    int i = n - 2, j;
    while (i >= 0 && a[i] >= a[i + 1])
        i--;
    if (i < 0)
        return 0;
    j = n - 1;
    while (a[j] <= a[i])
        j--;
    {
        int t = a[i]; a[i] = a[j]; a[j] = t;
    }
    for (i = i + 1, j = n - 1; i < j; i++, j--) {
        int t = a[i]; a[i] = a[j]; a[j] = t;
    }
    return 1;
}

static void scenario_idr_small_permutations(struct idr_api *api)
{
    static const unsigned int bases[] = { 0, 7 };
    unsigned int bi;
    outf("idr-small-permutations\n");
    for (bi = 0; bi < 2; bi++) {
        int cap;
        for (cap = 1; cap <= 4; cap++) {
            int perm[4];
            int i;
            unsigned long long permno = 0;
            for (i = 0; i < cap; i++)
                perm[i] = i;
            do {
                struct idr idr;
                int ids[4];
                int pos;
                idr_init_base_host(&idr, bases[bi]);
                outf("case base%u cap%d perm%llu\n", bases[bi], cap, permno);
                for (i = 0; i < cap; i++) {
                    ids[i] = api->idr_alloc(&idr, payload((unsigned int)i + 1), (int)bases[bi],
                                            (int)(bases[bi] + (unsigned int)cap), GFP_KERNEL);
                    outf("fill i%d ret%d find%lu\n", i, ids[i],
                         canon_value((unsigned long)api->idr_find(&idr, (unsigned long)ids[i])));
                }
                outf("full ret%d\n", api->idr_alloc(&idr, payload(90), (int)bases[bi],
                                                   (int)(bases[bi] + (unsigned int)cap), GFP_KERNEL));
                for (pos = 0; pos < cap; pos++) {
                    unsigned long id = bases[bi] + (unsigned int)perm[pos];
                    void *removed = api->idr_remove(&idr, id);
                    outf("rm id%lu ret%lu find%lu\n", id, canon_value((unsigned long)removed),
                         canon_value((unsigned long)api->idr_find(&idr, id)));
                }
                outf("rm-absent %lu reuse %d\n",
                     canon_value((unsigned long)api->idr_remove(&idr, bases[bi])),
                     api->idr_alloc(&idr, payload(91), (int)bases[bi],
                                    (int)(bases[bi] + (unsigned int)cap), GFP_KERNEL));
                idr_destroy(&idr);
                permno++;
            } while (next_permutation(perm, cap));
        }
    }
}

static void scenario_idr_ranges_boundaries(struct idr_api *api)
{
    struct idr idr;
    uint32_t next;
    int i;
    static const struct {
        uint32_t next;
        unsigned long max;
    } direct[] = {
        { 0, 0 }, { 0, 2 }, { 2, 2 }, { 3, 2 }, { 0, ULONG_MAX },
        { UINT32_MAX, 0 }, { UINT32_MAX, 31 },
    };

    outf("idr-ranges-boundaries\n");
    idr_init_base_host(&idr, 0);
    outf("neg-start %d\n", api->idr_alloc(&idr, payload(1), -1, 10, GFP_KERNEL));
    outf("empty-inverted %d\n", api->idr_alloc(&idr, payload(1), 5, 5, GFP_KERNEL));
    outf("endzero-a %d\n", api->idr_alloc(&idr, payload(1), INT_MAX - 2, 0, GFP_KERNEL));
    outf("endzero-b %d\n", api->idr_alloc(&idr, payload(2), INT_MAX - 2, 0, GFP_KERNEL));
    outf("endzero-c %d\n", api->idr_alloc(&idr, payload(3), INT_MAX - 2, 0, GFP_KERNEL));
    outf("endzero-full %d\n", api->idr_alloc(&idr, payload(4), INT_MAX - 2, 0, GFP_KERNEL));
    {
        int64_t hi;
        for (hi = INT_MAX - 2; hi <= INT_MAX; hi++)
            outf("highfind%lld %lu\n", (long long)hi,
                 canon_value((unsigned long)api->idr_find(&idr, (unsigned long)hi)));
    }
    idr_destroy(&idr);

    idr_init_base_host(&idr, 3);
    for (i = 0; i < (int)(sizeof(direct) / sizeof(direct[0])); i++) {
        next = direct[i].next;
        outf("direct%u ret%d next-before%x", i,
             api->idr_alloc_u32(&idr, payload(20 + i), &next, direct[i].max, GFP_KERNEL), direct[i].next);
        outf(" next-after%x\n", next);
    }
    next = 1;
    outf("below-base ret%d next%x\n", api->idr_alloc_u32(&idr, payload(40), &next, 10, GFP_KERNEL), next);
    next = 2;
    outf("below-base2 ret%d next%x\n", api->idr_alloc_u32(&idr, payload(41), &next, 10, GFP_KERNEL), next);
    outf("replace-miss %lx replace-hit %lu replace-badbase %lx\n",
         canon_value((unsigned long)api->idr_replace(&idr, payload(50), 99)),
         canon_value((unsigned long)api->idr_replace(&idr, payload(51), 3)),
         canon_value((unsigned long)api->idr_replace(&idr, payload(52), 0)));
    idr_destroy(&idr);
}

static int iter_callback(int id, void *p, void *data)
{
    int ret = 0;
    outf("itercb id%d p%lu data%lu\n", id, canon_value((unsigned long)p), canon_value((unsigned long)data));
    if ((unsigned long)data == 0x5150UL && id == 4)
        ret = 77;
    return ret;
}

static void scenario_idr_iteration_replace(struct idr_api *api)
{
    struct idr idr;
    static const unsigned long sparse[] = { 0, 1, 2, 63, 64, 65, 4095, 4096, 65536, 1U << 20 };
    size_t i;
    int id;
    unsigned long ulid;
    void *entry;

    outf("idr-iteration-replace\n");
    idr_init_base_host(&idr, 0);
    for (i = 0; i < sizeof(sparse) / sizeof(sparse[0]); i++) {
        uint32_t next = (uint32_t)sparse[i];
        outf("sparse%lu ret%d next%x\n", sparse[i],
             api->idr_alloc_u32(&idr, payload(100 + i), &next, sparse[i], GFP_KERNEL), next);
    }
    outf("foreach-ret %d\n", api->idr_for_each(&idr, iter_callback, (void *)0x4444UL));
    outf("foreach-stop %d\n", api->idr_for_each(&idr, iter_callback, (void *)0x5150UL));

    id = 0;
    while ((entry = api->idr_get_next(&idr, &id)) != NULL) {
        outf("getnext id%d entry%lu\n", id, canon_value((unsigned long)entry));
        if (id >= (1 << 20) || id == INT_MAX)
            break;
        id++;
    }
    outf("getnext-end id%d entry%lu\n", id, canon_value((unsigned long)entry));

    ulid = 63;
    entry = api->idr_get_next_ul(&idr, &ulid);
    outf("getnextul63 id%lu entry%lu\n", ulid, canon_value((unsigned long)entry));
    ulid = 66;
    entry = api->idr_get_next_ul(&idr, &ulid);
    outf("getnextul66 id%lu entry%lu\n", ulid, canon_value((unsigned long)entry));
    ulid = ULONG_MAX;
    entry = api->idr_get_next_ul(&idr, &ulid);
    outf("getnextulmax id%lu entry%lu\n", ulid, canon_value((unsigned long)entry));
    id = -1;
    entry = api->idr_get_next(&idr, &id);
    outf("getnextneg id%d entry%lu\n", id, canon_value((unsigned long)entry));

    for (i = 0; i < sizeof(sparse) / sizeof(sparse[0]); i++) {
        void *old = api->idr_replace(&idr, payload(200 + i), sparse[i]);
        outf("replace%lu old%lu new%lu\n", sparse[i], canon_value((unsigned long)old),
             canon_value((unsigned long)api->idr_find(&idr, sparse[i])));
    }
    idr_destroy(&idr);
}

static void scenario_idr_cyclic(struct idr_api *api)
{
    struct idr idr;
    int ids[8];
    int i;
    outf("idr-cyclic\n");
    idr_init_base_host(&idr, 0);
    for (i = 0; i < 6; i++) {
        ids[i] = api->idr_alloc_cyclic(&idr, payload(300 + i), 0, 6, GFP_KERNEL);
        outf("cycfill%d ret%d next%u\n", i, ids[i], idr.idr_next);
    }
    outf("cycfull ret%d next%u\n", api->idr_alloc_cyclic(&idr, payload(399), 0, 6, GFP_KERNEL), idr.idr_next);
    outf("rm2 %lu\n", canon_value((unsigned long)api->idr_remove(&idr, 2)));
    outf("cycafterrm ret%d next%u\n", api->idr_alloc_cyclic(&idr, payload(398), 0, 6, GFP_KERNEL), idr.idr_next);
    outf("rm0 %lu\n", canon_value((unsigned long)api->idr_remove(&idr, 0)));
    idr.idr_next = 5;
    outf("cycwrap5 ret%d next%u\n", api->idr_alloc_cyclic(&idr, payload(397), 0, 6, GFP_KERNEL), idr.idr_next);
    idr.idr_next = UINT32_MAX;
    outf("cycnegstart ret%d next%u\n", api->idr_alloc_cyclic(&idr, payload(396), -5, 3, GFP_KERNEL), idr.idr_next);
    idr.idr_next = 2;
    outf("cycemptyend ret%d next%u\n", api->idr_alloc_cyclic(&idr, payload(395), 2, 2, GFP_KERNEL), idr.idr_next);
    idr_destroy(&idr);

    /* Explicit cyclic unsigned-cursor wraparound at the inclusive INT_MAX
     * end=0 boundary, plus retry wrap at an exclusive positive end.
     */
    idr_init_base_host(&idr, 0);
    idr.idr_next = (unsigned int)INT_MAX;
    outf("cyintmax-a ret%d next%u\n", api->idr_alloc_cyclic(&idr, payload(410), 0, 0, GFP_KERNEL), idr.idr_next);
    outf("cyintmax-b ret%d next%u\n", api->idr_alloc_cyclic(&idr, payload(411), 0, 0, GFP_KERNEL), idr.idr_next);
    outf("cyintmax-rm %lu\n", canon_value((unsigned long)api->idr_remove(&idr, (unsigned long)INT_MAX)));
    idr.idr_next = (unsigned int)INT_MAX;
    outf("cyintmax-reuse ret%d next%u\n", api->idr_alloc_cyclic(&idr, payload(412), 0, 0, GFP_KERNEL), idr.idr_next);
    idr_destroy(&idr);

    idr_init_base_host(&idr, 0);
    for (i = 0; i < 3; i++)
        outf("cyendfill%d ret%d\n", i, api->idr_alloc_cyclic(&idr, payload(420 + i), 0, 3, GFP_KERNEL));
    outf("cyend-rm0 %lu\n", canon_value((unsigned long)api->idr_remove(&idr, 0)));
    idr.idr_next = 3;
    outf("cyend-retrywrap ret%d next%u\n", api->idr_alloc_cyclic(&idr, payload(423), 0, 3, GFP_KERNEL), idr.idr_next);
    idr_destroy(&idr);

    idr_init_base_host(&idr, 0);
    idr.idr_next = (unsigned int)(INT_MAX - 1);
    outf("cyexmax-fill-a ret%d next%u\n",
         api->idr_alloc_cyclic(&idr, payload(430), INT_MAX - 2, INT_MAX, GFP_KERNEL), idr.idr_next);
    outf("cyexmax-fill-b ret%d next%u\n",
         api->idr_alloc_cyclic(&idr, payload(431), INT_MAX - 2, INT_MAX, GFP_KERNEL), idr.idr_next);
    outf("cyexmax-full ret%d next%u\n",
         api->idr_alloc_cyclic(&idr, payload(431), INT_MAX - 2, INT_MAX, GFP_KERNEL), idr.idr_next);
    outf("cyexmax-rm %lu\n", canon_value((unsigned long)api->idr_remove(&idr, (unsigned long)(INT_MAX - 2))));
    outf("cyexmax-retry ret%d next%u\n",
         api->idr_alloc_cyclic(&idr, payload(432), INT_MAX - 2, INT_MAX, GFP_KERNEL), idr.idr_next);
    idr_destroy(&idr);
}

static void scenario_idr_random_model(struct idr_api *api)
{
    struct idr idr;
    void *model[96] = { NULL };
    uint32_t state = 0x12345678U;
    int op;
    outf("idr-random-model\n");
    idr_init_base_host(&idr, 0);
    for (op = 0; op < 1400; op++) {
        unsigned int id;
        int choice;
        state = state * 1664525U + 1013904223U;
        id = (state >> 16) % 96;
        choice = (state >> 24) % 6;
        if (choice <= 1) {
            int first = -1;
            int j;
            int ret;
            for (j = 0; j < 96; j++) {
                if (!model[j]) { first = j; break; }
            }
            ret = api->idr_alloc(&idr, payload((unsigned int)op + 1), 0, 96, GFP_KERNEL);
            if (ret >= 0 && ret < 96)
                model[ret] = payload((unsigned int)op + 1);
            outf("op%d alloc id%d ret%d expect%d\n", op, id, ret, first);
        } else if (choice == 2) {
            void *ret = api->idr_remove(&idr, id);
            outf("op%d rm id%u ret%lu expect%lu\n", op, id, canon_value((unsigned long)ret),
                 canon_value((unsigned long)model[id]));
            model[id] = NULL;
        } else if (choice == 3) {
            void *ret = api->idr_find(&idr, id);
            outf("op%d find id%u ret%lu expect%lu\n", op, id, canon_value((unsigned long)ret),
                 canon_value((unsigned long)model[id]));
        } else if (choice == 4) {
            void *newp = payload(0x5000U + (unsigned int)op);
            void *ret = api->idr_replace(&idr, newp, id);
            outf("op%d replace id%u ret%lu expect%lu\n", op, id, canon_value((unsigned long)ret),
                 canon_value((unsigned long)model[id]));
            if (model[id])
                model[id] = newp;
        } else {
            int cursor = (int)id;
            void *ret = api->idr_get_next(&idr, &cursor);
            outf("op%d nextfrom%u id%d ret%lu\n", op, id, cursor, canon_value((unsigned long)ret));
        }
    }
    idr_destroy(&idr);
}

static void scenario_idr_preload(struct idr_api *api)
{
    struct idr idr;
    int a, b;
    outf("idr-preload\n");
    idr_init_base_host(&idr, 0);
    idr_preload(GFP_NOWAIT);
    a = api->idr_alloc(&idr, payload(601), 70, 90, GFP_NOWAIT);
    b = api->idr_alloc(&idr, payload(602), 70, 90, GFP_NOWAIT);
    outf("preload alloc %d %d find %lu\n", a, b,
         canon_value((unsigned long)api->idr_find(&idr, (unsigned long)a)));
    rust_helper_rt_local_unlock_preloads();
    idr_destroy(&idr);
}

/* ------------------------------------------------------------------------
 * IDA scenarios.
 * --------------------------------------------------------------------- */

static void scenario_ida_small_permutations(struct idr_api *api)
{
    int cap;
    outf("ida-small-permutations\n");
    for (cap = 1; cap <= 4; cap++) {
        int perm[4];
        int i;
        unsigned long long permno = 0;
        for (i = 0; i < cap; i++)
            perm[i] = i;
        do {
            struct ida ida;
            int ids[4];
            int pos;
            ida_init_host(&ida);
            outf("ida-case cap%d perm%llu\n", cap, permno);
            for (i = 0; i < cap; i++) {
                ids[i] = api->ida_alloc_range(&ida, 0, (unsigned int)cap - 1, GFP_KERNEL);
                outf("ida-fill i%d ret%d first%d\n", i, ids[i],
                     api->ida_find_first_range(&ida, 0, (unsigned int)cap - 1));
            }
            outf("ida-full ret%d\n", api->ida_alloc_range(&ida, 0, (unsigned int)cap - 1, GFP_KERNEL));
            for (pos = 0; pos < cap; pos++) {
                api->ida_free(&ida, (unsigned int)perm[pos]);
                outf("ida-free%d first%d\n", perm[pos],
                     api->ida_find_first_range(&ida, 0, (unsigned int)cap - 1));
            }
            api->ida_free(&ida, 0);
            outf("ida-reuse ret%d\n", api->ida_alloc_range(&ida, 0, (unsigned int)cap - 1, GFP_KERNEL));
            api->ida_destroy(&ida);
            permno++;
        } while (next_permutation(perm, cap));
    }
}

static void scenario_ida_ranges_boundaries(struct idr_api *api)
{
    struct ida ida;
    int r;
    outf("ida-ranges-boundaries\n");
    ida_init_host(&ida);
    outf("min-negative %d\n", api->ida_alloc_range(&ida, 0x80000000U, 0xffffffffU, GFP_KERNEL));
    outf("find-min-negative %d\n", api->ida_find_first_range(&ida, 0x80000000U, 0xffffffffU));
    r = api->ida_alloc_range(&ida, 0, 0xffffffffU, GFP_KERNEL);
    outf("max-unsigned ret%d first%d\n", r, api->ida_find_first_range(&ida, 0, 0xffffffffU));
    api->ida_free(&ida, (unsigned int)r);

    r = api->ida_alloc_range(&ida, (unsigned int)INT_MAX, 0xffffffffU, GFP_KERNEL);
    outf("intmax ret%d first%d full%d\n", r,
         api->ida_find_first_range(&ida, (unsigned int)INT_MAX, 0xffffffffU),
         api->ida_alloc_range(&ida, (unsigned int)INT_MAX, 0xffffffffU, GFP_KERNEL));
    api->ida_free(&ida, (unsigned int)INT_MAX);
    api->ida_destroy(&ida);

    ida_init_host(&ida);
    outf("empty-first %d\n", api->ida_find_first_range(&ida, 0, 100));
    outf("r00 %d full%d\n", api->ida_alloc_range(&ida, 0, 0, GFP_KERNEL),
         api->ida_alloc_range(&ida, 0, 0, GFP_KERNEL));
    api->ida_free(&ida, 0);
    outf("r22 %d first21 %d first33 %d\n", api->ida_alloc_range(&ida, 2, 2, GFP_KERNEL),
         api->ida_find_first_range(&ida, 2, 1), api->ida_find_first_range(&ida, 3, 3));
    api->ida_free(&ida, 2);
    api->ida_free(&ida, 2);
    api->ida_free(&ida, 0x80000000U);
    outf("invalid-free-first %d\n", api->ida_find_first_range(&ida, 0, 100));
    api->ida_destroy(&ida);
}

static void scenario_ida_value_bitmap_transition(struct idr_api *api)
{
    struct ida ida;
    int i;
    unsigned long long hash = 0xcbf29ce484222325ULL;
    static const unsigned int frees[] = { 0, 1, 61, 62, 63, 64, 65, 70, 1023, 1024, 1025, 1100 };
    size_t fi;

    outf("ida-value-bitmap-transition\n");
    ida_init_host(&ida);
    for (i = 0; i <= 1100; i++) {
        int r = api->ida_alloc_range(&ida, 0, 1100, GFP_KERNEL);
        hash ^= (unsigned int)r;
        hash *= 1099511628211ULL;
        if (i < 80 || i >= 1018)
            outf("chunkfill%d ret%d\n", i, r);
    }
    outf("chunkfill-hash %llx full%d\n", hash, api->ida_alloc_range(&ida, 0, 1100, GFP_KERNEL));
    for (fi = 0; fi < sizeof(frees) / sizeof(frees[0]); fi++) {
        api->ida_free(&ida, frees[fi]);
        outf("chunkfree%u first0-1100%d first60-70%d first1000-1100%d\n", frees[fi],
             api->ida_find_first_range(&ida, 0, 1100),
             api->ida_find_first_range(&ida, 60, 70),
             api->ida_find_first_range(&ida, 1000, 1100));
    }
    for (fi = 0; fi < sizeof(frees) / sizeof(frees[0]); fi++) {
        int r = api->ida_alloc_range(&ida, 0, 1100, GFP_KERNEL);
        outf("chunkrealloc%u ret%d\n", frees[fi], r);
    }
    api->ida_destroy(&ida);
    outf("postdestroy alloc%d first%d\n", api->ida_alloc_range(&ida, 0, 10, GFP_KERNEL),
         api->ida_find_first_range(&ida, 0, 10));
    api->ida_destroy(&ida);
}

static void scenario_ida_random_model(struct idr_api *api)
{
    struct ida ida;
    bool allocated[192] = { false };
    uint32_t state = 0xabcdef01U;
    int op;
    outf("ida-random-model\n");
    ida_init_host(&ida);
    for (op = 0; op < 1600; op++) {
        unsigned int id;
        int choice;
        state = state * 1103515245U + 12345U;
        id = (state >> 16) % 192;
        choice = (state >> 24) % 5;
        if (choice <= 1) {
            int first = -1;
            int j;
            int ret;
            for (j = 0; j < 192; j++) {
                if (!allocated[j]) { first = j; break; }
            }
            ret = api->ida_alloc_range(&ida, 0, 191, GFP_KERNEL);
            if (ret >= 0 && ret < 192)
                allocated[ret] = true;
            outf("iop%d alloc id%u ret%d expect%d\n", op, id, ret, first);
        } else if (choice == 2) {
            bool was = allocated[id];
            api->ida_free(&ida, id);
            allocated[id] = false;
            outf("iop%d free id%u was%d\n", op, id, was);
        } else if (choice == 3) {
            unsigned int min = id % 100;
            unsigned int max = min + (id % 80);
            int expected = -1;
            int ret;
            int j;
            if (max > 191)
                max = 191;
            for (j = (int)min; j <= (int)max; j++) {
                if (allocated[j]) { expected = j; break; }
            }
            ret = api->ida_find_first_range(&ida, min, max);
            outf("iop%d first %u-%u ret%d expect%d\n", op, min, max, ret, expected);
        } else {
            bool was = allocated[id];
            api->ida_free(&ida, id);
            if (was) {
                int ret = api->ida_alloc_range(&ida, 0, 191, GFP_KERNEL);
                if (ret >= 0 && ret < 192)
                    allocated[ret] = true;
                outf("iop%d reuse id%u was%d ret%d\n", op, id, was, ret);
            } else {
                allocated[id] = false;
                outf("iop%d doublefree id%u\n", op, id);
            }
        }
    }
    api->ida_destroy(&ida);
}

static void scenario_ida_alloc_failure_once(struct idr_api *api)
{
    struct ida ida;
    int i;
    unsigned long long hash = 0xcbf29ce484222325ULL;
    outf("ida-failure-once\n");
    ida_init_host(&ida);
    for (i = 0; i <= 82; i++) {
        int r = api->ida_alloc_range(&ida, 0, 82, GFP_KERNEL);
        hash ^= (unsigned int)(uint32_t)r;
        hash *= 1099511628211ULL;
        if (i < 8 || i >= 76 || r < 0)
            outf("failfill%d ret%d\n", i, r);
    }
    outf("failfill-hash %llx first%d\n", hash, api->ida_find_first_range(&ida, 0, 82));
    api->ida_destroy(&ida);
}

static void scenario_alloc_failure_persistent(struct idr_api *api)
{
    struct ida ida;
    struct idr idr;
    outf("alloc-failure-persistent\n");
    ida_init_host(&ida);
    outf("ida64-enomem %d\n", api->ida_alloc_range(&ida, 64, 70, GFP_KERNEL));
    api->ida_destroy(&ida);
    idr_init_base_host(&idr, 0);
    outf("idrhigh-enomem %d\n", api->idr_alloc(&idr, payload(701), 4096, 4097, GFP_NOWAIT));
    outf("idrzero-maybe %d\n", api->idr_alloc(&idr, payload(702), 0, 1, GFP_NOWAIT));
    idr_destroy(&idr);
}

static void scenario_api_divergence(struct idr_api *api)
{
    struct idr idr;
    struct ida ida;
    outf("api-divergence\n");
    idr_init_base_host(&idr, 0);
    ida_init_host(&ida);
    outf("end-inclusive-idr %d %d %d\n",
         api->idr_alloc(&idr, payload(801), 5, 6, GFP_KERNEL),
         api->idr_alloc(&idr, payload(802), 5, 6, GFP_KERNEL),
         api->idr_alloc(&idr, payload(803), 5, 7, GFP_KERNEL));
    outf("end-inclusive-ida %d %d %d\n",
         api->ida_alloc_range(&ida, 5, 5, GFP_KERNEL),
         api->ida_alloc_range(&ida, 5, 5, GFP_KERNEL),
         api->ida_alloc_range(&ida, 5, 6, GFP_KERNEL));
    outf("negative-start-idr %d negative-min-ida %d\n",
         api->idr_alloc(&idr, payload(804), -1, 2, GFP_KERNEL),
         api->ida_alloc_range(&ida, 0x80000001U, 0xffffffffU, GFP_KERNEL));
    idr_destroy(&idr);
    api->ida_destroy(&ida);
}

/* ------------------------------------------------------------------------ */

int main(void)
{
    int pass = 0, fail = 0;
    int i;
    struct {
        const char *name;
        scenario_fn fn;
        int fail_mode;
        unsigned long fail_at;
    } cases[] = {
        { "idr-small-permutations", scenario_idr_small_permutations, 0, 0 },
        { "idr-ranges-boundaries", scenario_idr_ranges_boundaries, 0, 0 },
        { "idr-iteration-replace", scenario_idr_iteration_replace, 0, 0 },
        { "idr-cyclic", scenario_idr_cyclic, 0, 0 },
        { "idr-random-model", scenario_idr_random_model, 0, 0 },
        { "idr-preload", scenario_idr_preload, 0, 0 },
        { "ida-small-permutations", scenario_ida_small_permutations, 0, 0 },
        { "ida-ranges-boundaries", scenario_ida_ranges_boundaries, 0, 0 },
        { "ida-value-bitmap-transition", scenario_ida_value_bitmap_transition, 0, 0 },
        { "ida-random-model", scenario_ida_random_model, 0, 0 },
        { "alloc-failure-persistent", scenario_alloc_failure_persistent, 2, 0 },
        { "api-divergence", scenario_api_divergence, 0, 0 },
    };

    for (i = 0; i < 2; i++) {
        int j;
        for (j = 0; j < 14; j++)
            kmalloc_caches[i][j] = &kmalloc_cache_cookies[i][j];
    }

    for (i = 0; i < (int)(sizeof(cases) / sizeof(cases[0])); i++) {
        if (run_case(cases[i].name, cases[i].fn, cases[i].fail_mode, cases[i].fail_at))
            pass++;
        else
            fail++;
    }
    for (i = 1; i <= 18; i++) {
        char name[80];
        snprintf(name, sizeof(name), "ida-failure-once-%02d", i);
        if (run_case(name, scenario_ida_alloc_failure_once, 1, (unsigned long)i))
            pass++;
        else
            fail++;
    }

    printf("IDR_DIFFERENTIAL_RESULT cases=%d pass=%d fail=%d total_events=%llu\n",
           pass + fail, pass, fail, total_event_count);
    return fail ? 1 : 0;
}
