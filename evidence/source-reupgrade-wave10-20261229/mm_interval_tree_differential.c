// SPDX-License-Identifier: GPL-2.0-only
/* Host differential harness for mm/interval_tree.c oracle vs genuine Rust.
 * Both implementations share the same pristine rbtree provider.  The two
 * augmented rbtree entry points are interposed so rotation callbacks are
 * logged and forwarded at exactly the upstream boundary.  Validation-only
 * tooling; not part of the kernel build.
 */
#define _GNU_SOURCE
#include <inttypes.h>
#include <limits.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define CAP 96U
#define EVENT_CAP 8192U
#define PAGE_SHIFT_ACTIVE 12U

struct rb_node {
    unsigned long __rb_parent_color;
    struct rb_node *rb_right;
    struct rb_node *rb_left;
};

struct rb_root {
    struct rb_node *rb_node;
};

struct rb_root_cached {
    struct rb_root rb_root;
    struct rb_node *rb_leftmost;
};

struct shared_vma_rb {
    struct rb_node rb;
    unsigned long rb_subtree_last;
};

/* Exact active offsets used by mm/interval_tree.c.  The trailing byte array
 * only supplies host allocation padding; the implementation never uses it.
 */
struct test_vma {
    unsigned long vm_start;                  /* 0x00 */
    unsigned long vm_end;                    /* 0x08 */
    unsigned char pad_10[28];                /* 0x10..0x2b */
    unsigned int __vm_anon_pgoff_lo;          /* 0x2c */
    unsigned char pad_30[32];                /* 0x30..0x4f */
    unsigned long vm_pgoff;                  /* 0x50 */
    unsigned char pad_58[44];                /* 0x58..0x83 */
    unsigned int __vm_anon_pgoff_hi;          /* 0x84 */
    struct shared_vma_rb shared;             /* 0x88 */
    unsigned char tail[256 - 0x88 - sizeof(struct shared_vma_rb)];
} __attribute__((aligned(64)));

struct test_mapping {
    unsigned char pad_00[0x40];
    struct rb_root_cached i_mmap;            /* 0x40 */
    unsigned char tail[32];
};

struct test_anon_vma {
    void *root;                              /* 0x00 */
    unsigned char rwsem[32];                 /* 0x08..0x27 */
    int refcount;                            /* 0x28 */
    unsigned char pad_2c[4];
    unsigned long num_children;              /* 0x30 */
    unsigned long num_active_vmas;           /* 0x38 */
    void *parent;                            /* 0x40 */
    struct rb_root_cached rb_root;           /* 0x48 */
};

struct test_anon_vma_chain {
    struct test_vma *vma;                    /* 0x00 */
    struct test_anon_vma *anon_vma;          /* 0x08 */
    void *same_vma_next;                     /* 0x10 */
    void *same_vma_prev;                     /* 0x18 */
    struct rb_node rb;                       /* 0x20 */
    unsigned long rb_subtree_last;           /* 0x38 */
};

_Static_assert(offsetof(struct test_vma, vm_start) == 0x00, "vm_start offset");
_Static_assert(offsetof(struct test_vma, vm_end) == 0x08, "vm_end offset");
_Static_assert(offsetof(struct test_vma, __vm_anon_pgoff_lo) == 0x2c, "anon-lo offset");
_Static_assert(offsetof(struct test_vma, vm_pgoff) == 0x50, "vm_pgoff offset");
_Static_assert(offsetof(struct test_vma, __vm_anon_pgoff_hi) == 0x84, "anon-hi offset");
_Static_assert(offsetof(struct test_vma, shared) == 0x88, "shared offset");
_Static_assert(offsetof(struct test_vma, shared.rb) == 0x88, "shared.rb offset");
_Static_assert(offsetof(struct test_vma, shared.rb_subtree_last) == 0xa0, "subtree offset");
_Static_assert(offsetof(struct test_mapping, i_mmap) == 0x40, "i_mmap offset");
_Static_assert(sizeof(struct rb_node) == 24, "rb_node size");
_Static_assert(sizeof(struct rb_root_cached) == 16, "rb_root_cached size");
_Static_assert(offsetof(struct test_anon_vma, rb_root) == 0x48, "anon root offset");
_Static_assert(sizeof(struct test_anon_vma) == 0x58, "anon_vma size");
_Static_assert(offsetof(struct test_anon_vma_chain, rb) == 0x20, "avc rb offset");
_Static_assert(offsetof(struct test_anon_vma_chain, rb_subtree_last) == 0x38, "avc subtree offset");
_Static_assert(sizeof(struct test_anon_vma_chain) == 0x40, "avc size");

typedef void (*augment_rotate_fn)(struct rb_node *old, struct rb_node *new);

extern void mapping_rmap_tree_insert_oracle(struct test_vma *, struct test_mapping *);
extern void mapping_rmap_tree_insert_after_oracle(struct test_vma *, struct test_vma *, struct test_mapping *);
extern void mapping_rmap_tree_remove_oracle(struct test_vma *, struct test_mapping *);
extern struct test_vma *mapping_rmap_tree_iter_first_oracle(struct test_mapping *, unsigned long, unsigned long);
extern struct test_vma *mapping_rmap_tree_iter_next_oracle(struct test_vma *, unsigned long, unsigned long);
extern void anon_rmap_tree_insert_oracle(struct test_anon_vma_chain *, struct test_anon_vma *);
extern void anon_rmap_tree_remove_oracle(struct test_anon_vma_chain *, struct test_anon_vma *);
extern struct test_anon_vma_chain *anon_rmap_tree_iter_first_oracle(struct test_anon_vma *, unsigned long, unsigned long);
extern struct test_anon_vma_chain *anon_rmap_tree_iter_next_oracle(struct test_anon_vma_chain *, unsigned long, unsigned long);

extern void mapping_rmap_tree_insert(struct test_vma *, struct test_mapping *);
extern void mapping_rmap_tree_insert_after(struct test_vma *, struct test_vma *, struct test_mapping *);
extern void mapping_rmap_tree_remove(struct test_vma *, struct test_mapping *);
extern struct test_vma *mapping_rmap_tree_iter_first(struct test_mapping *, unsigned long, unsigned long);
extern struct test_vma *mapping_rmap_tree_iter_next(struct test_vma *, unsigned long, unsigned long);
extern void anon_rmap_tree_insert(struct test_anon_vma_chain *, struct test_anon_vma *);
extern void anon_rmap_tree_remove(struct test_anon_vma_chain *, struct test_anon_vma *);
extern struct test_anon_vma_chain *anon_rmap_tree_iter_first(struct test_anon_vma *, unsigned long, unsigned long);
extern struct test_anon_vma_chain *anon_rmap_tree_iter_next(struct test_anon_vma_chain *, unsigned long, unsigned long);

/* Real pristine rbtree entry points, renamed in the harness copy. */
extern void __rb_insert_augmented_real(struct rb_node *, struct rb_root *, augment_rotate_fn);
extern void __rb_erase_color_real(struct rb_node *, struct rb_root *, augment_rotate_fn);
extern struct rb_node *rb_next(struct rb_node *);

struct event {
    unsigned char kind;
    int old_index;
    int new_index;
};

struct event_stream {
    struct event events[EVENT_CAP];
    size_t len;
};

struct pair {
    struct test_vma ovma[CAP];
    struct test_vma rvma[CAP];
    struct test_mapping omapping;
    struct test_mapping rmapping;
    bool mactive[CAP];

    struct test_anon_vma_chain oavc[CAP];
    struct test_anon_vma_chain ravc[CAP];
    struct test_anon_vma oanon;
    struct test_anon_vma ranon;
    bool aactive[CAP];
};

static struct event_stream event_streams[2];
static unsigned int active_event_stream;
static augment_rotate_fn current_rotate;
static const struct test_vma *current_vma_nodes;
static const struct test_anon_vma_chain *current_avc_nodes;
static int current_lookup_kind;
static uint64_t checks;
static uint64_t failures;
static uint64_t rotation_events;
static uint64_t insert_after_operations;
static uint64_t mapping_mutations;
static uint64_t anon_mutations;

static void mismatch(const char *phase, const char *what)
{
    if (failures < 60)
        fprintf(stderr, "mm-interval mismatch: phase=%s what=%s\n", phase, what);
    failures++;
}

static void expect_u64(uint64_t a, uint64_t b, const char *phase, const char *what)
{
    checks++;
    if (a != b)
        mismatch(phase, what);
}

static int vma_index_from_rb(const struct test_vma *nodes, struct rb_node *rb)
{
    size_t i;
    if (!rb)
        return -1;
    for (i = 0; i < CAP; i++) {
        if (&nodes[i].shared.rb == rb)
            return (int)i;
    }
    return -2;
}

static int avc_index_from_rb(const struct test_anon_vma_chain *nodes, struct rb_node *rb)
{
    size_t i;
    if (!rb)
        return -1;
    for (i = 0; i < CAP; i++) {
        if (&nodes[i].rb == rb)
            return (int)i;
    }
    return -2;
}

static int lookup_index(struct rb_node *rb)
{
    if (!rb)
        return -1;
    if (current_lookup_kind == 1)
        return vma_index_from_rb(current_vma_nodes, rb);
    if (current_lookup_kind == 2)
        return avc_index_from_rb(current_avc_nodes, rb);
    return -3;
}

static int vma_index_from_node(const struct test_vma *nodes, const struct test_vma *node)
{
    size_t i;
    if (!node)
        return -1;
    for (i = 0; i < CAP; i++) {
        if (&nodes[i] == node)
            return (int)i;
    }
    return -2;
}

static int avc_index_from_node(const struct test_anon_vma_chain *nodes,
                               const struct test_anon_vma_chain *node)
{
    size_t i;
    if (!node)
        return -1;
    for (i = 0; i < CAP; i++) {
        if (&nodes[i] == node)
            return (int)i;
    }
    return -2;
}

static void event_reset(unsigned int stream)
{
    event_streams[stream].len = 0;
}

static void event_log(unsigned char kind, struct rb_node *old, struct rb_node *new)
{
    struct event_stream *stream = &event_streams[active_event_stream];
    rotation_events++;
    if (stream->len < EVENT_CAP) {
        stream->events[stream->len].kind = kind;
        stream->events[stream->len].old_index = lookup_index(old);
        stream->events[stream->len].new_index = lookup_index(new);
        stream->len++;
    }
}

static void compare_event_streams(const char *phase)
{
    size_t i;
    expect_u64(event_streams[0].len, event_streams[1].len, phase, "rotation-event-count");
    if (event_streams[0].len != event_streams[1].len)
        return;
    for (i = 0; i < event_streams[0].len; i++) {
        expect_u64(event_streams[0].events[i].kind, event_streams[1].events[i].kind,
                   phase, "rotation-event-kind");
        expect_u64((uint64_t)event_streams[0].events[i].old_index,
                   (uint64_t)event_streams[1].events[i].old_index,
                   phase, "rotation-old-index");
        expect_u64((uint64_t)event_streams[0].events[i].new_index,
                   (uint64_t)event_streams[1].events[i].new_index,
                   phase, "rotation-new-index");
    }
}

/* Harness boundary used by both target objects.  It records every actual
 * rbtree rotation, then invokes the target object's own augmented callback at
 * exactly the point the pristine rbtree implementation would invoke it.
 */
static void rotate_interposer(struct rb_node *old, struct rb_node *new)
{
    event_log('R', old, new);
    current_rotate(old, new);
}

void __rb_insert_augmented(struct rb_node *node, struct rb_root *root,
                           augment_rotate_fn rotate)
{
    current_rotate = rotate;
    __rb_insert_augmented_real(node, root, rotate_interposer);
}

void __rb_erase_color(struct rb_node *parent, struct rb_root *root,
                      augment_rotate_fn rotate)
{
    current_rotate = rotate;
    __rb_erase_color_real(parent, root, rotate_interposer);
}

static uint64_t rng_state = 0x9e3779b97f4a7c15ULL;

static uint64_t rnd64(void)
{
    uint64_t x = rng_state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    rng_state = x;
    return x * 0x2545f4914f6cdd1dULL;
}

static unsigned int rnd_below(unsigned int limit)
{
    return (unsigned int)(rnd64() % limit);
}

static unsigned long vma_pages_host(const struct test_vma *vma)
{
    return (vma->vm_end - vma->vm_start) >> PAGE_SHIFT_ACTIVE;
}

static unsigned long mapping_start_host(const struct test_vma *vma)
{
    return vma->vm_pgoff;
}

static unsigned long mapping_last_host(const struct test_vma *vma)
{
    return vma->vm_pgoff + vma_pages_host(vma) - 1;
}

static unsigned long anon_start_host(const struct test_vma *vma)
{
    return ((unsigned long)vma->__vm_anon_pgoff_hi << 32) + vma->__vm_anon_pgoff_lo;
}

static unsigned long anon_last_host(const struct test_vma *vma)
{
    return anon_start_host(vma) + vma_pages_host(vma) - 1;
}

static void interval_for_mode(size_t i, int mode, bool anon, unsigned long *start,
                              unsigned long *last)
{
    unsigned long a, b;
    uint64_t z;

    switch (mode) {
    case 0:
        *start = (unsigned long)i * 4;
        *last = *start + 2;
        return;
    case 1:
        *start = (unsigned long)i;
        *last = *start + (unsigned long)(i % 5);
        return;
    case 2:
        /* Dense duplicate starts with differing nested lengths. */
        *start = 10 + (unsigned long)(i % 3);
        *last = *start + 3 + (unsigned long)(i % 4);
        return;
    case 3:
        a = (unsigned long)(i % 31);
        *start = a;
        *last = 100 - a;
        return;
    case 4:
        *start = (unsigned long)i * 8;
        *last = *start + 7;
        return;
    case 5:
        if (anon) {
            /* Cross and surround the 32-bit anon-pgoff split-word boundary. */
            switch (i % 8) {
            case 0: *start = 0; *last = 0; return;
            case 1: *start = 0xfffffffeUL; *last = 0x100000001UL; return;
            case 2: *start = 0xffffffffUL; *last = 0xffffffffUL; return;
            case 3: *start = 0x100000000UL; *last = 0x100000002UL; return;
            case 4: *start = 0x1fffffffeUL; *last = 0x200000001UL; return;
            case 5: *start = 0xffffff00UL; *last = 0xffffff03UL; return;
            case 6: *start = 0x1000000fcUL; *last = 0x100000103UL; return;
            default: *start = 0xdead0000UL; *last = 0xdead0003UL; return;
            }
        }
        switch (i % 8) {
        case 0: *start = 0; *last = 0; return;
        case 1: *start = ULONG_MAX; *last = ULONG_MAX; return;
        case 2: *start = 0; *last = 3; return;
        case 3: *start = ULONG_MAX - 3; *last = ULONG_MAX; return;
        case 4: *start = 99; *last = 100; return;
        case 5: *start = 100; *last = 101; return;
        case 6: *start = 0x7fffffffUL; *last = 0x80000001UL; return;
        default: *start = 0xfffffff0UL; *last = 0xfffffff3UL; return;
        }
    default:
        z = (i + 1) * 0x9e3779b97f4a7c15ULL;
        z ^= z >> 29;
        z *= 0xbf58476d1ce4e5b9ULL;
        a = (unsigned long)(z % 223);
        b = (unsigned long)((z >> 17) % 223);
        if (a > b) {
            unsigned long t = a;
            a = b;
            b = t;
        }
        if (anon && (i % 7) == 0) {
            a += 0xfffffff0UL;
            b += 0xfffffff0UL;
        }
        *start = a;
        *last = b;
        return;
    }
}

static void init_vma(struct test_vma *vma, unsigned long start, unsigned long last)
{
    unsigned long pages = last - start + 1;
    memset(vma, 0, sizeof(*vma));
    vma->vm_start = 0x10000000UL + start * 0x1000UL;
    vma->vm_end = vma->vm_start + pages * 0x1000UL;
    vma->vm_pgoff = start;
    vma->__vm_anon_pgoff_lo = (unsigned int)start;
    vma->__vm_anon_pgoff_hi = (unsigned int)(start >> 32);
    vma->shared.rb_subtree_last = last;
}

static void reset_pair(struct pair *pair, int mode)
{
    size_t i;
    memset(pair, 0, sizeof(*pair));
    for (i = 0; i < CAP; i++) {
        unsigned long ms, ml, as, al;
        interval_for_mode(i, mode, false, &ms, &ml);
        interval_for_mode(i, mode, true, &as, &al);
        /* One VMA has one page count.  The file and anonymous trees may use
         * different pgoff bases, but upstream derives both inclusive endpoints
         * from that same page count.  Normalize the anonymous endpoint width
         * to the file interval width while retaining the anonymous base,
         * including split-word boundary-crossing bases.
         */
        al = as + (ml - ms);
        init_vma(&pair->ovma[i], ms, ml);
        init_vma(&pair->rvma[i], ms, ml);

        pair->ovma[i].__vm_anon_pgoff_lo = (unsigned int)as;
        pair->ovma[i].__vm_anon_pgoff_hi = (unsigned int)(as >> 32);
        pair->rvma[i].__vm_anon_pgoff_lo = (unsigned int)as;
        pair->rvma[i].__vm_anon_pgoff_hi = (unsigned int)(as >> 32);

        pair->oavc[i].vma = &pair->ovma[i];
        pair->oavc[i].anon_vma = &pair->oanon;
        pair->oavc[i].rb_subtree_last = al;
        pair->ravc[i].vma = &pair->rvma[i];
        pair->ravc[i].anon_vma = &pair->ranon;
        pair->ravc[i].rb_subtree_last = al;
    }
}

static void compare_mapping_state(const struct pair *pair, const char *phase)
{
    size_t i;
    int oroot = vma_index_from_rb(pair->ovma, pair->omapping.i_mmap.rb_root.rb_node);
    int rroot = vma_index_from_rb(pair->rvma, pair->rmapping.i_mmap.rb_root.rb_node);
    int oleft = vma_index_from_rb(pair->ovma, pair->omapping.i_mmap.rb_leftmost);
    int rleft = vma_index_from_rb(pair->rvma, pair->rmapping.i_mmap.rb_leftmost);

    expect_u64((uint64_t)oroot, (uint64_t)rroot, phase, "mapping-root-index");
    expect_u64((uint64_t)oleft, (uint64_t)rleft, phase, "mapping-leftmost-index");

    for (i = 0; i < CAP; i++) {
        const struct rb_node *a = &pair->ovma[i].shared.rb;
        const struct rb_node *b = &pair->rvma[i].shared.rb;
        expect_u64((uint64_t)vma_index_from_rb(pair->ovma, (struct rb_node *)(a->__rb_parent_color & ~3UL)),
                   (uint64_t)vma_index_from_rb(pair->rvma, (struct rb_node *)(b->__rb_parent_color & ~3UL)),
                   phase, "mapping-parent-index");
        expect_u64(a->__rb_parent_color & 3, b->__rb_parent_color & 3,
                   phase, "mapping-parent-color-lowbits");
        expect_u64((uint64_t)vma_index_from_rb(pair->ovma, a->rb_left),
                   (uint64_t)vma_index_from_rb(pair->rvma, b->rb_left),
                   phase, "mapping-left-index");
        expect_u64((uint64_t)vma_index_from_rb(pair->ovma, a->rb_right),
                   (uint64_t)vma_index_from_rb(pair->rvma, b->rb_right),
                   phase, "mapping-right-index");
        expect_u64(pair->ovma[i].shared.rb_subtree_last,
                   pair->rvma[i].shared.rb_subtree_last,
                   phase, "mapping-subtree-last");
        expect_u64(mapping_start_host(&pair->ovma[i]),
                   mapping_start_host(&pair->rvma[i]),
                   phase, "mapping-input-start");
        expect_u64(mapping_last_host(&pair->ovma[i]),
                   mapping_last_host(&pair->rvma[i]),
                   phase, "mapping-input-last");
    }
}

static void compare_anon_state(const struct pair *pair, const char *phase)
{
    size_t i;
    int oroot = avc_index_from_rb(pair->oavc, pair->oanon.rb_root.rb_root.rb_node);
    int rroot = avc_index_from_rb(pair->ravc, pair->ranon.rb_root.rb_root.rb_node);
    int oleft = avc_index_from_rb(pair->oavc, pair->oanon.rb_root.rb_leftmost);
    int rleft = avc_index_from_rb(pair->ravc, pair->ranon.rb_root.rb_leftmost);

    expect_u64((uint64_t)oroot, (uint64_t)rroot, phase, "anon-root-index");
    expect_u64((uint64_t)oleft, (uint64_t)rleft, phase, "anon-leftmost-index");

    for (i = 0; i < CAP; i++) {
        const struct rb_node *a = &pair->oavc[i].rb;
        const struct rb_node *b = &pair->ravc[i].rb;
        expect_u64((uint64_t)avc_index_from_rb(pair->oavc, (struct rb_node *)(a->__rb_parent_color & ~3UL)),
                   (uint64_t)avc_index_from_rb(pair->ravc, (struct rb_node *)(b->__rb_parent_color & ~3UL)),
                   phase, "anon-parent-index");
        expect_u64(a->__rb_parent_color & 3, b->__rb_parent_color & 3,
                   phase, "anon-parent-color-lowbits");
        expect_u64((uint64_t)avc_index_from_rb(pair->oavc, a->rb_left),
                   (uint64_t)avc_index_from_rb(pair->ravc, b->rb_left),
                   phase, "anon-left-index");
        expect_u64((uint64_t)avc_index_from_rb(pair->oavc, a->rb_right),
                   (uint64_t)avc_index_from_rb(pair->ravc, b->rb_right),
                   phase, "anon-right-index");
        expect_u64(pair->oavc[i].rb_subtree_last,
                   pair->ravc[i].rb_subtree_last,
                   phase, "anon-subtree-last");
        expect_u64(anon_start_host(pair->oavc[i].vma),
                   anon_start_host(pair->ravc[i].vma),
                   phase, "anon-input-start");
        expect_u64(anon_last_host(pair->oavc[i].vma),
                   anon_last_host(pair->ravc[i].vma),
                   phase, "anon-input-last");
    }
}

static void mapping_insert_op(struct pair *pair, size_t index, const char *phase)
{
    current_lookup_kind = 1;

    active_event_stream = 0;
    current_vma_nodes = pair->ovma;
    event_reset(0);
    mapping_rmap_tree_insert_oracle(&pair->ovma[index], &pair->omapping);

    active_event_stream = 1;
    current_vma_nodes = pair->rvma;
    event_reset(1);
    mapping_rmap_tree_insert(&pair->rvma[index], &pair->rmapping);

    pair->mactive[index] = true;
    mapping_mutations++;
    compare_event_streams(phase);
    compare_mapping_state(pair, phase);
}

static void mapping_insert_after_op(struct pair *pair, size_t index, size_t prev,
                                    const char *phase)
{
    current_lookup_kind = 1;

    active_event_stream = 0;
    current_vma_nodes = pair->ovma;
    event_reset(0);
    mapping_rmap_tree_insert_after_oracle(&pair->ovma[index], &pair->ovma[prev],
                                          &pair->omapping);

    active_event_stream = 1;
    current_vma_nodes = pair->rvma;
    event_reset(1);
    mapping_rmap_tree_insert_after(&pair->rvma[index], &pair->rvma[prev],
                                   &pair->rmapping);

    pair->mactive[index] = true;
    mapping_mutations++;
    insert_after_operations++;
    compare_event_streams(phase);
    compare_mapping_state(pair, phase);
}

static void mapping_remove_op(struct pair *pair, size_t index, const char *phase)
{
    current_lookup_kind = 1;

    active_event_stream = 0;
    current_vma_nodes = pair->ovma;
    event_reset(0);
    mapping_rmap_tree_remove_oracle(&pair->ovma[index], &pair->omapping);

    active_event_stream = 1;
    current_vma_nodes = pair->rvma;
    event_reset(1);
    mapping_rmap_tree_remove(&pair->rvma[index], &pair->rmapping);

    pair->mactive[index] = false;
    mapping_mutations++;
    compare_event_streams(phase);
    compare_mapping_state(pair, phase);
}

static void anon_insert_op(struct pair *pair, size_t index, const char *phase)
{
    current_lookup_kind = 2;

    active_event_stream = 0;
    current_avc_nodes = pair->oavc;
    event_reset(0);
    anon_rmap_tree_insert_oracle(&pair->oavc[index], &pair->oanon);

    active_event_stream = 1;
    current_avc_nodes = pair->ravc;
    event_reset(1);
    anon_rmap_tree_insert(&pair->ravc[index], &pair->ranon);

    pair->aactive[index] = true;
    anon_mutations++;
    compare_event_streams(phase);
    compare_anon_state(pair, phase);
}

static void anon_remove_op(struct pair *pair, size_t index, const char *phase)
{
    current_lookup_kind = 2;

    active_event_stream = 0;
    current_avc_nodes = pair->oavc;
    event_reset(0);
    anon_rmap_tree_remove_oracle(&pair->oavc[index], &pair->oanon);

    active_event_stream = 1;
    current_avc_nodes = pair->ravc;
    event_reset(1);
    anon_rmap_tree_remove(&pair->ravc[index], &pair->ranon);

    pair->aactive[index] = false;
    anon_mutations++;
    compare_event_streams(phase);
    compare_anon_state(pair, phase);
}

static void compare_mapping_query(struct pair *pair, unsigned long start,
                                  unsigned long last, const char *phase)
{
    struct test_vma *a, *b;
    size_t steps = 0;

    a = mapping_rmap_tree_iter_first_oracle(&pair->omapping, start, last);
    b = mapping_rmap_tree_iter_first(&pair->rmapping, start, last);
    expect_u64((uint64_t)vma_index_from_node(pair->ovma, a),
               (uint64_t)vma_index_from_node(pair->rvma, b),
               phase, "mapping-iter-first-index");

    while (a && b && steps < CAP + 2) {
        a = mapping_rmap_tree_iter_next_oracle(a, start, last);
        b = mapping_rmap_tree_iter_next(b, start, last);
        expect_u64((uint64_t)vma_index_from_node(pair->ovma, a),
                   (uint64_t)vma_index_from_node(pair->rvma, b),
                   phase, "mapping-iter-next-index");
        steps++;
    }
    expect_u64((uint64_t)(a == NULL), (uint64_t)(b == NULL), phase,
               "mapping-iter-end-agreement");
}

static void compare_anon_query(struct pair *pair, unsigned long start,
                               unsigned long last, const char *phase)
{
    struct test_anon_vma_chain *a, *b;
    size_t steps = 0;

    a = anon_rmap_tree_iter_first_oracle(&pair->oanon, start, last);
    b = anon_rmap_tree_iter_first(&pair->ranon, start, last);
    expect_u64((uint64_t)avc_index_from_node(pair->oavc, a),
               (uint64_t)avc_index_from_node(pair->ravc, b),
               phase, "anon-iter-first-index");

    while (a && b && steps < CAP + 2) {
        a = anon_rmap_tree_iter_next_oracle(a, start, last);
        b = anon_rmap_tree_iter_next(b, start, last);
        expect_u64((uint64_t)avc_index_from_node(pair->oavc, a),
                   (uint64_t)avc_index_from_node(pair->ravc, b),
                   phase, "anon-iter-next-index");
        steps++;
    }
    expect_u64((uint64_t)(a == NULL), (uint64_t)(b == NULL), phase,
               "anon-iter-end-agreement");
}

static size_t choose_inactive(const bool active[CAP], unsigned int salt)
{
    size_t start = rnd_below(CAP);
    size_t i;
    for (i = 0; i < CAP; i++) {
        size_t index = (start + i + salt) % CAP;
        if (!active[index])
            return index;
    }
    return CAP;
}

static size_t choose_active(const bool active[CAP])
{
    size_t start = rnd_below(CAP);
    size_t i;
    for (i = 0; i < CAP; i++) {
        size_t index = (start + i) % CAP;
        if (active[index])
            return index;
    }
    return CAP;
}

static size_t choose_insert_after_pair(const struct pair *pair, size_t *prev_out)
{
    size_t first = rnd_below(CAP);
    size_t i, j;
    for (i = 0; i < CAP; i++) {
        size_t prev = (first + i) % CAP;
        unsigned long ps;
        if (!pair->mactive[prev])
            continue;
        ps = mapping_start_host(&pair->ovma[prev]);
        for (j = 0; j < CAP; j++) {
            size_t node = (prev + 1 + j) % CAP;
            if (!pair->mactive[node] && mapping_start_host(&pair->ovma[node]) == ps) {
                *prev_out = prev;
                return node;
            }
        }
    }
    return CAP;
}

static void query_matrix(struct pair *pair, const char *phase)
{
    static const unsigned long qs[] = {
        0, 1, 10, 11, 20, 50, 99, 100, 101, 200,
        0xfffffffeUL, 0xffffffffUL, 0x100000000UL,
        ULONG_MAX - 3, ULONG_MAX
    };
    size_t i, j;
    for (i = 0; i < sizeof(qs) / sizeof(qs[0]); i++) {
        for (j = i; j < sizeof(qs) / sizeof(qs[0]); j += 5) {
            compare_mapping_query(pair, qs[i], qs[j], phase);
            compare_anon_query(pair, qs[i], qs[j], phase);
        }
    }
    for (i = 0; i < 40; i++) {
        unsigned long a = (unsigned long)(rnd64() % 260);
        unsigned long width = (unsigned long)(rnd64() % 90);
        compare_mapping_query(pair, a, a + width, phase);
        compare_anon_query(pair, a, a + width, phase);
    }
}

static void run_mode(int mode)
{
    struct pair *pair = calloc(1, sizeof(*pair));
    unsigned int step;
    size_t active_count = 0;
    char phase[128];

    if (!pair)
        abort();
    reset_pair(pair, mode);

    snprintf(phase, sizeof(phase), "mode%d-empty", mode);
    compare_mapping_state(pair, phase);
    compare_anon_state(pair, phase);
    query_matrix(pair, phase);

    for (step = 0; step < 420; step++) {
        size_t index;
        snprintf(phase, sizeof(phase), "mode%d-step%u", mode, step);

        if (active_count == 0 || (active_count < CAP && rnd_below(100) < 62)) {
            index = choose_inactive(pair->mactive, 0);
            if (index == CAP)
                continue;
            if (active_count != 0 && rnd_below(100) < 28) {
                size_t prev = CAP;
                size_t after = choose_insert_after_pair(pair, &prev);
                if (after != CAP) {
                    mapping_insert_after_op(pair, after, prev, phase);
                    index = after;
                } else {
                    mapping_insert_op(pair, index, phase);
                }
            } else {
                mapping_insert_op(pair, index, phase);
            }

            /* Anonymous insertion follows the same activation pattern, using
             * the ordinary insertion operation because upstream has no anon
             * insert_after entry point.
             */
            anon_insert_op(pair, index, phase);
            active_count++;
        } else {
            index = choose_active(pair->mactive);
            if (index == CAP)
                continue;
            mapping_remove_op(pair, index, phase);
            anon_remove_op(pair, index, phase);
            active_count--;
        }

        if ((step % 17) == 0) {
            unsigned long a = (unsigned long)(rnd64() % 260);
            unsigned long width = (unsigned long)(rnd64() % 120);
            compare_mapping_query(pair, a, a + width, phase);
            compare_anon_query(pair, a, a + width, phase);
        }
    }

    snprintf(phase, sizeof(phase), "mode%d-pre-drain", mode);
    query_matrix(pair, phase);

    /* Drain in a nontrivial order to exercise all erase successor cases. */
    while (active_count != 0) {
        size_t index = choose_active(pair->mactive);
        snprintf(phase, sizeof(phase), "mode%d-drain", mode);
        mapping_remove_op(pair, index, phase);
        anon_remove_op(pair, index, phase);
        active_count--;
    }

    snprintf(phase, sizeof(phase), "mode%d-empty-final", mode);
    compare_mapping_state(pair, phase);
    compare_anon_state(pair, phase);
    query_matrix(pair, phase);
    free(pair);
}

static void run_targeted_insert_after(void)
{
    struct pair *pair = calloc(1, sizeof(*pair));
    size_t group[32];
    size_t n = 0;
    size_t i;
    if (!pair)
        abort();
    reset_pair(pair, 2);

    /* In mode 2, starts repeat with period three.  Build a long same-start
     * chain using insert_after in forward and reverse insertion orders.
     */
    for (i = 0; i < CAP && n < 20; i++) {
        if (mapping_start_host(&pair->ovma[i]) == 10)
            group[n++] = i;
    }
    if (n >= 8) {
        mapping_insert_op(pair, group[0], "targeted-seed");
        anon_insert_op(pair, group[0], "targeted-seed");
        for (i = 1; i < 8; i++) {
            mapping_insert_after_op(pair, group[i], group[i - 1], "targeted-forward-chain");
            anon_insert_op(pair, group[i], "targeted-forward-chain");
        }
        for (i = 8; i < n; i++) {
            /* Insert every later duplicate directly after the chain seed,
             * pushing it between seed and prior successor.  This repeatedly
             * exercises the non-null prev->rb_right descent path.
             */
            mapping_insert_after_op(pair, group[i], group[0], "targeted-head-chain");
            anon_insert_op(pair, group[i], "targeted-head-chain");
        }
        query_matrix(pair, "targeted-insert-after-populated");
        for (i = 0; i < n; i++) {
            mapping_remove_op(pair, group[i], "targeted-drain");
            anon_remove_op(pair, group[i], "targeted-drain");
        }
    }
    free(pair);
}

int main(void)
{
    int mode;
    run_targeted_insert_after();
    for (mode = 0; mode <= 6; mode++)
        run_mode(mode);

    if (failures) {
        fprintf(stderr, "FAIL: %" PRIu64 " failures out of %" PRIu64 " checks\n",
                failures, checks);
        return 1;
    }
    printf("PASS: %" PRIu64 " checks, zero failures; rotations=%" PRIu64 ", insert_after_ops=%" PRIu64 ", mapping_mutations=%" PRIu64 ", anon_mutations=%" PRIu64 "\n",
           checks, rotation_events, insert_after_operations, mapping_mutations, anon_mutations);
    return 0;
}
