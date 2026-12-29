// SPDX-License-Identifier: GPL-2.0-only
/* Host-only adversarial differential harness for lib/interval_tree.  It
 * executes the renamed pristine C oracle object and the genuine Rust object
 * on identical interval-tree inputs while both share the same pristine rbtree
 * implementation.  The harness interposes the two out-of-line augmented
 * rbtree entry points so every rotation callback is logged before forwarding
 * to the target object's own interval-tree rotate callback; this reuses the
 * wave-2 event-stream machinery at exactly the interval-tree augmentation
 * boundary.  It compares complete topology, cached leftmost state, parent/
 * color/child structure, augmented maxima, insertion/removal rotation event
 * streams, overlap iteration sequences, direct subtree-search results, and
 * complete span-iterator state.  Validation-only tooling; not part of the
 * kernel build.
 */
#include <limits.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define CAP 160U
#define EVENT_CAP 4096U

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

struct interval_tree_node {
    struct rb_node rb;
    unsigned long start;
    unsigned long last;
    unsigned long __subtree_last;
};

struct interval_tree_span_iter {
    struct interval_tree_node *nodes[2];
    unsigned long first_index;
    unsigned long last_index;
    union {
        unsigned long start_hole;
        unsigned long start_used;
    };
    union {
        unsigned long last_hole;
        unsigned long last_used;
    };
    int is_hole;
};

typedef void (*augment_rotate_fn)(struct rb_node *old, struct rb_node *new);

extern void interval_tree_insert_oracle(struct interval_tree_node *node,
                                        struct rb_root_cached *root);
extern void interval_tree_remove_oracle(struct interval_tree_node *node,
                                        struct rb_root_cached *root);
extern struct interval_tree_node *interval_tree_subtree_search_oracle(
    struct interval_tree_node *node, unsigned long start, unsigned long last);
extern struct interval_tree_node *interval_tree_iter_first_oracle(
    struct rb_root_cached *root, unsigned long start, unsigned long last);
extern struct interval_tree_node *interval_tree_iter_next_oracle(
    struct interval_tree_node *node, unsigned long start, unsigned long last);
extern void interval_tree_span_iter_first_oracle(
    struct interval_tree_span_iter *iter, struct rb_root_cached *root,
    unsigned long first_index, unsigned long last_index);
extern void interval_tree_span_iter_next_oracle(struct interval_tree_span_iter *iter);
extern void interval_tree_span_iter_advance_oracle(
    struct interval_tree_span_iter *iter, struct rb_root_cached *root,
    unsigned long new_index);

extern void interval_tree_insert(struct interval_tree_node *node,
                                 struct rb_root_cached *root);
extern void interval_tree_remove(struct interval_tree_node *node,
                                 struct rb_root_cached *root);
extern struct interval_tree_node *interval_tree_subtree_search(
    struct interval_tree_node *node, unsigned long start, unsigned long last);
extern struct interval_tree_node *interval_tree_iter_first(
    struct rb_root_cached *root, unsigned long start, unsigned long last);
extern struct interval_tree_node *interval_tree_iter_next(
    struct interval_tree_node *node, unsigned long start, unsigned long last);
extern void interval_tree_span_iter_first(
    struct interval_tree_span_iter *iter, struct rb_root_cached *root,
    unsigned long first_index, unsigned long last_index);
extern void interval_tree_span_iter_next(struct interval_tree_span_iter *iter);
extern void interval_tree_span_iter_advance(
    struct interval_tree_span_iter *iter, struct rb_root_cached *root,
    unsigned long new_index);

/* Real pristine rbtree entry points, renamed in the harness copy. */
extern void __rb_insert_augmented_real(struct rb_node *node, struct rb_root *root,
                                       augment_rotate_fn rotate);
extern void __rb_erase_color_real(struct rb_node *parent, struct rb_root *root,
                                  augment_rotate_fn rotate);

struct test_it_node {
    struct interval_tree_node it;
    int index;
};

struct tree_pair {
    struct test_it_node onodes[CAP];
    struct test_it_node rnodes[CAP];
    struct rb_root_cached oroot;
    struct rb_root_cached rroot;
    bool active[CAP];
    size_t n;
};

struct event {
    uint8_t kind;
    int a;
    int b;
};

struct event_stream {
    struct event events[EVENT_CAP];
    size_t len;
};

static struct event_stream event_streams[2];
static unsigned int active_event_stream;
static augment_rotate_fn current_rotate;

static uint64_t checks;
static uint64_t failures;

static void mismatch(const char *phase, const char *what)
{
    if (failures < 40)
        fprintf(stderr, "interval-tree mismatch: phase=%s what=%s\n", phase, what);
    failures++;
}

static void expect_u64(uint64_t a, uint64_t b, const char *phase, const char *what)
{
    checks++;
    if (a != b)
        mismatch(phase, what);
}

static void expect_bool(bool a, bool b, const char *phase, const char *what)
{
    checks++;
    if (a != b)
        mismatch(phase, what);
}

static int it_index_from_rb(struct rb_node *rb)
{
    if (!rb)
        return -1;
    return ((struct test_it_node *)rb)->index;
}

static int it_index(struct interval_tree_node *node)
{
    if (!node)
        return -1;
    return ((struct test_it_node *)node)->index;
}

static void event_reset(unsigned int stream)
{
    event_streams[stream].len = 0;
}

static void event_log(uint8_t kind, const struct rb_node *a, const struct rb_node *b)
{
    struct event_stream *stream = &event_streams[active_event_stream];
    if (stream->len < EVENT_CAP) {
        stream->events[stream->len].kind = kind;
        stream->events[stream->len].a = a ? it_index_from_rb((struct rb_node *)a) : -1;
        stream->events[stream->len].b = b ? it_index_from_rb((struct rb_node *)b) : -1;
        stream->len++;
    }
}

static void compare_event_streams(const char *phase)
{
    size_t i;
    expect_u64(event_streams[0].len, event_streams[1].len, phase, "rotate-event-count");
    if (event_streams[0].len != event_streams[1].len)
        return;
    for (i = 0; i < event_streams[0].len; i++) {
        expect_u64(event_streams[0].events[i].kind, event_streams[1].events[i].kind,
                   phase, "rotate-event-kind");
        expect_u64((uint64_t)event_streams[0].events[i].a,
                   (uint64_t)event_streams[1].events[i].a, phase, "rotate-event-old-index");
        expect_u64((uint64_t)event_streams[0].events[i].b,
                   (uint64_t)event_streams[1].events[i].b, phase, "rotate-event-new-index");
    }
}

/* This wrapper is the harness boundary used by both target objects.  It logs
 * every actual rbtree rotation, then invokes the rotate callback supplied by
 * the target object at exactly the point the pristine rbtree would invoke it.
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

static uint32_t rnd_below(uint32_t limit)
{
    return (uint32_t)(rnd64() % limit);
}

static void interval_for_mode(size_t i, int mode, unsigned long *start, unsigned long *last)
{
    unsigned long a, b;
    uint64_t z;

    switch (mode) {
    case 0:
        *start = (unsigned long)i * 4;
        *last = *start + 3;
        return;
    case 1:
        *start = (unsigned long)i;
        *last = *start + (unsigned long)(i % 5);
        return;
    case 2:
        /* Dense duplicate starts with nested/duplicate lasts. */
        *start = 10 + (unsigned long)(i % 3);
        *last = 20 + (unsigned long)(i % 4);
        return;
    case 3:
        a = (unsigned long)(i % 31);
        *start = a;
        *last = 200 - a;
        return;
    case 4:
        /* Exact endpoint-touching blocks. */
        *start = (unsigned long)i * 8;
        *last = *start + 7;
        return;
    case 5:
        switch (i % 8) {
        case 0: *start = 0; *last = 0; return;
        case 1: *start = ULONG_MAX; *last = ULONG_MAX; return;
        case 2: *start = 0; *last = ULONG_MAX; return;
        case 3: *start = 0; *last = 100; return;
        case 4: *start = 100; *last = 200; return;
        case 5: *start = 200; *last = ULONG_MAX; return;
        case 6: *start = ULONG_MAX - 10; *last = ULONG_MAX; return;
        default: *start = 99; *last = 100; return;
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
        *start = a;
        *last = b;
        return;
    }
}

static void reset_pair(struct tree_pair *pair, size_t n, int mode)
{
    size_t i;
    memset(pair, 0, sizeof(*pair));
    pair->n = n;
    for (i = 0; i < n; i++) {
        unsigned long s, l;
        interval_for_mode(i, mode, &s, &l);
        pair->onodes[i].it.start = s;
        pair->onodes[i].it.last = l;
        pair->onodes[i].it.__subtree_last = l;
        pair->rnodes[i].it = pair->onodes[i].it;
        pair->onodes[i].index = (int)i;
        pair->rnodes[i].index = (int)i;
    }
}

static int rb_parent_index(struct rb_node *rb)
{
    struct rb_node *parent = (struct rb_node *)(rb->__rb_parent_color & ~3UL);
    return it_index_from_rb(parent);
}

static unsigned long validate_augmented_node(struct rb_node *rb,
                                             const char *phase,
                                             const char *implname)
{
    struct interval_tree_node *node;
    unsigned long maxl, leftmax = 0, rightmax = 0;

    if (!rb)
        return 0;
    node = (struct interval_tree_node *)rb;
    if (rb->rb_left)
        leftmax = validate_augmented_node(rb->rb_left, phase, implname);
    if (rb->rb_right)
        rightmax = validate_augmented_node(rb->rb_right, phase, implname);

    maxl = node->last;
    if (rb->rb_left && ((struct interval_tree_node *)rb->rb_left)->__subtree_last > maxl)
        maxl = ((struct interval_tree_node *)rb->rb_left)->__subtree_last;
    if (rb->rb_right && ((struct interval_tree_node *)rb->rb_right)->__subtree_last > maxl)
        maxl = ((struct interval_tree_node *)rb->rb_right)->__subtree_last;

    checks++;
    if (node->__subtree_last != maxl)
        mismatch(phase, implname);
    (void)leftmax;
    (void)rightmax;
    return maxl;
}

static void compare_full(struct tree_pair *pair, const char *phase)
{
    size_t i;

    expect_u64((uint64_t)it_index_from_rb(pair->oroot.rb_root.rb_node),
               (uint64_t)it_index_from_rb(pair->rroot.rb_root.rb_node), phase, "root-index");
    expect_u64((uint64_t)it_index_from_rb(pair->oroot.rb_leftmost),
               (uint64_t)it_index_from_rb(pair->rroot.rb_leftmost), phase, "leftmost-index");

    for (i = 0; i < pair->n; i++) {
        struct rb_node *o = &pair->onodes[i].it.rb;
        struct rb_node *r = &pair->rnodes[i].it.rb;
        expect_u64(pair->onodes[i].it.start, pair->rnodes[i].it.start, phase, "start");
        expect_u64(pair->onodes[i].it.last, pair->rnodes[i].it.last, phase, "last");
        expect_u64(pair->onodes[i].it.__subtree_last, pair->rnodes[i].it.__subtree_last,
                   phase, "subtree-last");
        expect_u64(o->__rb_parent_color & 3, r->__rb_parent_color & 3,
                   phase, "color-lowbits");
        expect_u64((uint64_t)rb_parent_index(o), (uint64_t)rb_parent_index(r),
                   phase, "parent-index");
        expect_u64((uint64_t)it_index_from_rb(o->rb_left),
                   (uint64_t)it_index_from_rb(r->rb_left), phase, "left-index");
        expect_u64((uint64_t)it_index_from_rb(o->rb_right),
                   (uint64_t)it_index_from_rb(r->rb_right), phase, "right-index");
    }

    if (pair->oroot.rb_root.rb_node)
        (void)validate_augmented_node(pair->oroot.rb_root.rb_node, phase, "oracle-augmented-invariant");
    if (pair->rroot.rb_root.rb_node)
        (void)validate_augmented_node(pair->rroot.rb_root.rb_node, phase, "rust-augmented-invariant");
}

static void compare_query(struct tree_pair *pair, unsigned long start, unsigned long last,
                          const char *phase)
{
    struct interval_tree_node *o = interval_tree_iter_first_oracle(&pair->oroot, start, last);
    struct interval_tree_node *r = interval_tree_iter_first(&pair->rroot, start, last);
    bool expected[CAP] = { false };
    bool oseen[CAP] = { false };
    bool rseen[CAP] = { false };
    size_t i, count = 0;

    for (i = 0; i < pair->n; i++) {
        if (pair->active[i] && start <= pair->onodes[i].it.last &&
            pair->onodes[i].it.start <= last)
            expected[i] = true;
    }

    while (o || r) {
        int oi, ri;
        expect_bool(o != NULL, r != NULL, phase, "query-null-shape");
        if (!o || !r || count > pair->n)
            break;
        oi = it_index(o);
        ri = it_index(r);
        expect_u64((uint64_t)oi, (uint64_t)ri, phase, "query-index");
        expect_u64(o->start, r->start, phase, "query-start");
        expect_u64(o->last, r->last, phase, "query-last");
        checks++;
        if (oi < 0 || oi >= (int)pair->n || !expected[oi])
            mismatch(phase, "oracle-unexpected-query-node");
        checks++;
        if (ri < 0 || ri >= (int)pair->n || !expected[ri])
            mismatch(phase, "rust-unexpected-query-node");
        if (oi >= 0 && oi < (int)CAP)
            oseen[oi] = true;
        if (ri >= 0 && ri < (int)CAP)
            rseen[ri] = true;
        o = interval_tree_iter_next_oracle(o, start, last);
        r = interval_tree_iter_next(r, start, last);
        count++;
    }
    expect_bool(count <= pair->n, true, phase, "query-loop-free");

    for (i = 0; i < pair->n; i++) {
        expect_bool(oseen[i], expected[i], phase, "oracle-query-membership");
        expect_bool(rseen[i], expected[i], phase, "rust-query-membership");
    }
}

static void compare_query_battery(struct tree_pair *pair, const char *phase, bool broad)
{
    static const unsigned long fixed[][2] = {
        {0, ULONG_MAX}, {0, 0}, {1, 1}, {0, 1}, {5, 5},
        {10, 20}, {20, 30}, {50, 150}, {99, 100}, {100, 100},
        {100, 200}, {200, 200}, {201, 201}, {200, 201},
        {ULONG_MAX - 1, ULONG_MAX}, {ULONG_MAX, ULONG_MAX},
    };
    size_t i;
    unsigned int q;

    for (i = 0; i < sizeof(fixed) / sizeof(fixed[0]); i++) {
        if (!broad && i >= 8)
            break;
        compare_query(pair, fixed[i][0], fixed[i][1], phase);
    }

    for (q = 0; q < (broad ? 24U : 6U); q++) {
        unsigned long a = (unsigned long)rnd_below(256);
        unsigned long b = (unsigned long)rnd_below(256);
        if ((q % 11) == 0)
            b = ULONG_MAX;
        if (a > b) {
            unsigned long t = a;
            a = b;
            b = t;
        }
        compare_query(pair, a, b, phase);
    }
}

static void compare_subtree_search_export(struct tree_pair *pair, const char *phase)
{
    size_t i;
    unsigned int q;

    for (i = 0; i < pair->n; i++) {
        unsigned long starts[4], lasts[4];
        if (!pair->active[i])
            continue;
        starts[0] = 0;
        lasts[0] = 0;
        starts[1] = 0;
        lasts[1] = ULONG_MAX;
        starts[2] = pair->onodes[i].it.__subtree_last / 2;
        lasts[2] = starts[2] + 5;
        starts[3] = pair->onodes[i].it.__subtree_last;
        lasts[3] = ULONG_MAX;

        for (q = 0; q < 4; q++) {
            struct interval_tree_node *o;
            struct interval_tree_node *r;
            if (starts[q] > pair->onodes[i].it.__subtree_last || starts[q] > lasts[q])
                continue;
            o = interval_tree_subtree_search_oracle(&pair->onodes[i].it, starts[q], lasts[q]);
            r = interval_tree_subtree_search(&pair->rnodes[i].it, starts[q], lasts[q]);
            expect_u64((uint64_t)it_index(o), (uint64_t)it_index(r),
                       phase, "subtree-search-index");
        }
    }
}

static void compare_span_state(const struct interval_tree_span_iter *o,
                               const struct interval_tree_span_iter *r,
                               const char *phase)
{
    expect_u64((uint64_t)it_index(o->nodes[0]), (uint64_t)it_index(r->nodes[0]),
               phase, "span-node0-index");
    expect_u64((uint64_t)it_index(o->nodes[1]), (uint64_t)it_index(r->nodes[1]),
               phase, "span-node1-index");
    expect_u64(o->first_index, r->first_index, phase, "span-first-index");
    expect_u64(o->last_index, r->last_index, phase, "span-last-index");
    expect_u64(o->start_hole, r->start_hole, phase, "span-start-raw");
    expect_u64(o->last_hole, r->last_hole, phase, "span-last-raw");
    expect_u64((uint64_t)(uint32_t)o->is_hole, (uint64_t)(uint32_t)r->is_hole,
               phase, "span-is-hole-bits");
}

static void compare_span_iteration(struct tree_pair *pair, unsigned long start,
                                   unsigned long last, const char *phase)
{
    struct interval_tree_span_iter os, rs;
    unsigned int step;

    memset(&os, 0, sizeof(os));
    memset(&rs, 0, sizeof(rs));
    interval_tree_span_iter_first_oracle(&os, &pair->oroot, start, last);
    interval_tree_span_iter_first(&rs, &pair->rroot, start, last);
    compare_span_state(&os, &rs, phase);

    for (step = 0; step < CAP * 2 + 8; step++) {
        if (os.is_hole == -1 || rs.is_hole == -1) {
            expect_u64((uint64_t)(uint32_t)os.is_hole, (uint64_t)(uint32_t)rs.is_hole,
                       phase, "span-done-shape");
            break;
        }
        interval_tree_span_iter_next_oracle(&os);
        interval_tree_span_iter_next(&rs);
        compare_span_state(&os, &rs, phase);
    }
    expect_bool(os.is_hole == -1, rs.is_hole == -1, phase, "span-terminated");
}

static void compare_span_advance(struct tree_pair *pair, unsigned long start,
                                 unsigned long last, const char *phase)
{
    struct interval_tree_span_iter os, rs;
    unsigned long positions[12];
    unsigned int i, npos = 0;

    memset(&os, 0, sizeof(os));
    memset(&rs, 0, sizeof(rs));
    interval_tree_span_iter_first_oracle(&os, &pair->oroot, start, last);
    interval_tree_span_iter_first(&rs, &pair->rroot, start, last);
    compare_span_state(&os, &rs, phase);

    positions[npos++] = start;
    positions[npos++] = os.start_hole;
    positions[npos++] = os.start_hole + (os.last_hole - os.start_hole) / 2;
    positions[npos++] = os.last_hole;
    positions[npos++] = os.last_hole + 1;
    positions[npos++] = os.last_hole + 2;
    positions[npos++] = 0;
    positions[npos++] = 100;
    positions[npos++] = 200;
    positions[npos++] = ULONG_MAX - 1;
    positions[npos++] = ULONG_MAX;
    positions[npos++] = last + 1;

    for (i = 0; i < npos; i++) {
        interval_tree_span_iter_advance_oracle(&os, &pair->oroot, positions[i]);
        interval_tree_span_iter_advance(&rs, &pair->rroot, positions[i]);
        compare_span_state(&os, &rs, phase);
    }
}

static void compare_span_battery(struct tree_pair *pair, const char *phase, bool broad)
{
    static const unsigned long fixed[][2] = {
        {0, ULONG_MAX}, {0, 0}, {0, 1}, {10, 20}, {50, 150},
        {99, 100}, {100, 200}, {200, 201}, {201, ULONG_MAX},
        {ULONG_MAX - 1, ULONG_MAX}, {ULONG_MAX, ULONG_MAX},
    };
    size_t i;

    for (i = 0; i < sizeof(fixed) / sizeof(fixed[0]); i++) {
        if (!broad && i >= 5)
            break;
        compare_span_iteration(pair, fixed[i][0], fixed[i][1], phase);
        compare_span_advance(pair, fixed[i][0], fixed[i][1], phase);
    }
}

static void insert_pair(struct tree_pair *pair, size_t idx, unsigned long start,
                        unsigned long last, const char *phase)
{
    pair->onodes[idx].it.start = start;
    pair->onodes[idx].it.last = last;
    pair->rnodes[idx].it.start = start;
    pair->rnodes[idx].it.last = last;

    active_event_stream = 0;
    event_reset(0);
    interval_tree_insert_oracle(&pair->onodes[idx].it, &pair->oroot);
    active_event_stream = 1;
    event_reset(1);
    interval_tree_insert(&pair->rnodes[idx].it, &pair->rroot);
    pair->active[idx] = true;
    compare_event_streams(phase);
    compare_full(pair, phase);
    compare_query_battery(pair, phase, false);
}

static void remove_pair(struct tree_pair *pair, size_t idx, const char *phase)
{
    active_event_stream = 0;
    event_reset(0);
    interval_tree_remove_oracle(&pair->onodes[idx].it, &pair->oroot);
    active_event_stream = 1;
    event_reset(1);
    interval_tree_remove(&pair->rnodes[idx].it, &pair->rroot);
    pair->active[idx] = false;
    compare_event_streams(phase);
    compare_full(pair, phase);
    compare_query_battery(pair, phase, false);
}

static void permutation(size_t *order, size_t n, int kind)
{
    size_t i;
    for (i = 0; i < n; i++)
        order[i] = i;
    if (kind == 1) {
        for (i = 0; i < n / 2; i++) {
            size_t t = order[i];
            order[i] = order[n - 1 - i];
            order[n - 1 - i] = t;
        }
    } else if (kind == 2) {
        for (i = n; i > 1; i--) {
            size_t j = rnd_below((uint32_t)i);
            size_t t = order[i - 1];
            order[i - 1] = order[j];
            order[j] = t;
        }
    } else if (kind == 3) {
        /* Rotate by one third: always a true permutation, unlike a modular
         * multiplicative stride whose bijectivity depends on n.
         */
        for (i = 0; i < n; i++)
            order[i] = (i + n / 3) % n;
    }
}

static void deterministic_matrix(void)
{
    size_t order[CAP];
    int mode, kind;
    size_t n, i;

    rng_state = 0x6a09e667f3bcc909ULL;
    for (mode = 0; mode < 7; mode++) {
        for (kind = 0; kind < 4; kind++) {
            struct tree_pair p;
            n = 31 + (size_t)(mode * 11 + kind * 3);
            if (n > CAP)
                n = CAP;
            reset_pair(&p, n, mode);
            permutation(order, n, kind);
            for (i = 0; i < n; i++) {
                size_t idx = order[i];
                insert_pair(&p, idx, p.onodes[idx].it.start, p.onodes[idx].it.last,
                            "deterministic-insert");
            }
            compare_query_battery(&p, "deterministic-full-query", true);
            compare_subtree_search_export(&p, "deterministic-subtree-search");
            compare_span_battery(&p, "deterministic-full-span", true);

            for (i = 0; i < n; i += 3)
                remove_pair(&p, order[i], "deterministic-remove");
            compare_query_battery(&p, "deterministic-partial-query", true);
            compare_span_battery(&p, "deterministic-partial-span", false);
            for (i = n; i > 0; i--) {
                if ((i - 1) % 3)
                    remove_pair(&p, order[i - 1], "deterministic-remove-rest");
            }
        }
    }
}

static void random_interval(unsigned long *start, unsigned long *last)
{
    uint64_t z = rnd64();
    unsigned long a, b;

    switch (z % 14) {
    case 0: *start = 0; *last = 0; return;
    case 1: *start = ULONG_MAX; *last = ULONG_MAX; return;
    case 2: *start = 0; *last = ULONG_MAX; return;
    case 3: *start = 99; *last = 100; return;
    case 4: *start = 100; *last = 100; return;
    case 5: *start = 100; *last = 200; return;
    case 6: *start = 200; *last = 200; return;
    case 7: *start = 201; *last = 201; return;
    case 8: *start = ULONG_MAX - 1; *last = ULONG_MAX; return;
    default:
        a = (unsigned long)((z >> 8) % 257);
        b = (unsigned long)((z >> 24) % 257);
        if (a > b) {
            unsigned long t = a;
            a = b;
            b = t;
        }
        *start = a;
        *last = b;
        return;
    }
}

static void randomized_interleavings(void)
{
    struct tree_pair p;
    size_t active_count = 0;
    unsigned int step;

    rng_state = 0x452821e638d01377ULL;
    reset_pair(&p, CAP, 6);
    for (step = 0; step < 1500; step++) {
        size_t idx = rnd_below(CAP);
        uint64_t z = rnd64();

        if (!p.active[idx] && (active_count < CAP / 3 || (z & 0x20))) {
            unsigned long s, l;
            random_interval(&s, &l);
            insert_pair(&p, idx, s, l, "random-insert");
            active_count++;
        } else if (p.active[idx]) {
            remove_pair(&p, idx, "random-remove");
            active_count--;
        }

        if ((step % 101) == 0) {
            compare_query_battery(&p, "random-periodic-query", true);
            compare_subtree_search_export(&p, "random-periodic-subtree");
            compare_span_battery(&p, "random-periodic-span", false);
        }
    }
    compare_query_battery(&p, "random-final-query", true);
    compare_subtree_search_export(&p, "random-final-subtree");
    compare_span_battery(&p, "random-final-span", true);

    while (active_count) {
        size_t idx = rnd_below(CAP);
        if (!p.active[idx])
            continue;
        remove_pair(&p, idx, "random-drain");
        active_count--;
    }
}

static void exact_boundary_focused(void)
{
    static const unsigned long ivals[][2] = {
        {0, 50},      /* disjoint far before */
        {51, 99},     /* disjoint immediately before */
        {52, 100},    /* exact touching at query start */
        {60, 100},    /* exact touching inside endpoint */
        {80, 120},    /* interior overlap */
        {100, 200},   /* exact query coverage */
        {150, 200},   /* exact touching at query end */
        {200, 220},   /* exact touching after end */
        {201, 230},   /* disjoint immediately after */
        {231, 250},   /* disjoint far after */
        {0, ULONG_MAX},
        {100, 100},
        {200, 200},
        {99, 99},
        {201, 201},
    };
    size_t order[CAP];
    size_t ni = sizeof(ivals) / sizeof(ivals[0]);
    size_t i;

    for (int kind = 0; kind < 4; kind++) {
        struct tree_pair p;
        reset_pair(&p, ni, 0);
        for (i = 0; i < ni; i++) {
            p.onodes[i].it.start = ivals[i][0];
            p.onodes[i].it.last = ivals[i][1];
            p.rnodes[i].it.start = ivals[i][0];
            p.rnodes[i].it.last = ivals[i][1];
        }
        permutation(order, ni, kind);
        for (i = 0; i < ni; i++) {
            size_t idx = order[i];
            insert_pair(&p, idx, ivals[idx][0], ivals[idx][1], "boundary-insert");
        }

        compare_query(&p, 100, 200, "boundary-query-100-200");
        compare_query(&p, 99, 100, "boundary-query-99-100");
        compare_query(&p, 200, 201, "boundary-query-200-201");
        compare_query(&p, 100, 100, "boundary-query-point-100");
        compare_query(&p, 200, 200, "boundary-query-point-200");
        compare_query(&p, 0, ULONG_MAX, "boundary-query-full");
        compare_span_iteration(&p, 100, 200, "boundary-span-100-200");
        compare_span_advance(&p, 100, 200, "boundary-span-advance-100-200");

        for (i = 0; i < ni; i += 2)
            remove_pair(&p, order[i], "boundary-remove-even-positions");
        compare_query(&p, 100, 200, "boundary-query-after-removes");
        compare_span_iteration(&p, 100, 200, "boundary-span-after-removes");
    }
}

int main(void)
{
    exact_boundary_focused();
    deterministic_matrix();
    randomized_interleavings();

    printf("interval_tree differential: checks=%llu failures=%llu\n",
           (unsigned long long)checks, (unsigned long long)failures);
    return failures ? 1 : 0;
}
