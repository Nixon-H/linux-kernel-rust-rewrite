// SPDX-License-Identifier: GPL-2.0-or-later
/* Host-only adversarial differential harness for lib/timerqueue.  It executes
 * the renamed pristine C oracle object and the genuine Rust object on identical
 * timerqueue inputs while both share the same pristine rbtree implementation.
 * The harness compares return values, complete cached/linked rbtree topology,
 * expiration ordering, same-expiry insertion topology, node-clearing state,
 * iteration order, and linked-node chain state.  Validation-only tooling;
 * not part of the kernel build.
 */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define CAP 160U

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

struct rb_node_linked {
    struct rb_node node;
    struct rb_node_linked *prev;
    struct rb_node_linked *next;
};

struct rb_root_linked {
    struct rb_root rb_root;
    struct rb_node_linked *rb_leftmost;
};

struct timerqueue_node {
    struct rb_node node;
    int64_t expires;
};

struct timerqueue_head {
    struct rb_root_cached rb_root;
};

struct timerqueue_linked_node {
    struct rb_node_linked node;
    int64_t expires;
};

struct timerqueue_linked_head {
    struct rb_root_linked rb_root;
};

extern bool timerqueue_add_oracle(struct timerqueue_head *head,
                                  struct timerqueue_node *node);
extern bool timerqueue_del_oracle(struct timerqueue_head *head,
                                  struct timerqueue_node *node);
extern struct timerqueue_node *timerqueue_iterate_next_oracle(struct timerqueue_node *node);
extern bool timerqueue_linked_add_oracle(struct timerqueue_linked_head *head,
                                         struct timerqueue_linked_node *node);

extern bool timerqueue_add(struct timerqueue_head *head,
                           struct timerqueue_node *node);
extern bool timerqueue_del(struct timerqueue_head *head,
                           struct timerqueue_node *node);
extern struct timerqueue_node *timerqueue_iterate_next(struct timerqueue_node *node);
extern bool timerqueue_linked_add(struct timerqueue_linked_head *head,
                                  struct timerqueue_linked_node *node);

/* Provided once by the pristine rbtree oracle object linked into the harness. */
extern bool rb_erase_linked(struct rb_node_linked *node, struct rb_root_linked *root);

struct test_tq_node {
    struct timerqueue_node tq;
    int index;
};

struct test_tq_linked_node {
    struct timerqueue_linked_node tq;
    int index;
};

struct normal_pair {
    struct test_tq_node onodes[CAP];
    struct test_tq_node rnodes[CAP];
    struct timerqueue_head ohead;
    struct timerqueue_head rhead;
    bool active[CAP];
    size_t n;
};

struct linked_pair {
    struct test_tq_linked_node onodes[CAP];
    struct test_tq_linked_node rnodes[CAP];
    struct timerqueue_linked_head ohead;
    struct timerqueue_linked_head rhead;
    bool active[CAP];
    size_t n;
};

static uint64_t checks;
static uint64_t failures;

static void mismatch(const char *phase, const char *what)
{
    if (failures < 30)
        fprintf(stderr, "timerqueue mismatch: phase=%s what=%s\n", phase, what);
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

static int tq_index_from_rb(struct rb_node *rb)
{
    struct test_tq_node *n;
    if (!rb)
        return -1;
    /* timerqueue_node is the first member of the test node, and rb_node is
     * the first member of timerqueue_node, exactly as in the kernel layout.
     */
    n = (struct test_tq_node *)rb;
    return n->index;
}

static int linked_index_from_rb(struct rb_node *rb)
{
    struct test_tq_linked_node *n;
    if (!rb)
        return -1;
    n = (struct test_tq_linked_node *)rb;
    return n->index;
}

static int linked_index_from_lrb(struct rb_node_linked *rb)
{
    if (!rb)
        return -1;
    return ((struct test_tq_linked_node *)rb)->index;
}

static int rb_parent_index(struct rb_node *rb, bool linked)
{
    struct rb_node *parent = (struct rb_node *)(rb->__rb_parent_color & ~3UL);
    if (!parent)
        return -1;
    return linked ? linked_index_from_rb(parent) : tq_index_from_rb(parent);
}

static void rb_clear_node_host(struct rb_node *node)
{
    node->__rb_parent_color = (unsigned long)node;
}

static void normal_reset(struct normal_pair *p, size_t n)
{
    size_t i;
    memset(p, 0, sizeof(*p));
    p->n = n;
    for (i = 0; i < n; i++) {
        p->onodes[i].index = (int)i;
        p->rnodes[i].index = (int)i;
        rb_clear_node_host(&p->onodes[i].tq.node);
        rb_clear_node_host(&p->rnodes[i].tq.node);
    }
}

static void linked_reset(struct linked_pair *p, size_t n)
{
    size_t i;
    memset(p, 0, sizeof(*p));
    p->n = n;
    for (i = 0; i < n; i++) {
        p->onodes[i].index = (int)i;
        p->rnodes[i].index = (int)i;
        rb_clear_node_host(&p->onodes[i].tq.node.node);
        rb_clear_node_host(&p->rnodes[i].tq.node.node);
        p->onodes[i].tq.node.prev = NULL;
        p->onodes[i].tq.node.next = NULL;
        p->rnodes[i].tq.node.prev = NULL;
        p->rnodes[i].tq.node.next = NULL;
    }
}

static void compare_normal_full(struct normal_pair *p, const char *phase)
{
    size_t i;
    struct timerqueue_node *oiter;
    struct timerqueue_node *riter;
    size_t count = 0;
    int64_t oprev = INT64_MIN, rprev = INT64_MIN;

    expect_u64(tq_index_from_rb(p->ohead.rb_root.rb_root.rb_node),
               tq_index_from_rb(p->rhead.rb_root.rb_root.rb_node), phase, "root-index");
    expect_u64(tq_index_from_rb(p->ohead.rb_root.rb_leftmost),
               tq_index_from_rb(p->rhead.rb_root.rb_leftmost), phase, "leftmost-index");

    for (i = 0; i < p->n; i++) {
        struct rb_node *o = &p->onodes[i].tq.node;
        struct rb_node *r = &p->rnodes[i].tq.node;
        expect_u64((uint64_t)p->onodes[i].tq.expires,
                   (uint64_t)p->rnodes[i].tq.expires, phase, "expires");
        expect_u64(o->__rb_parent_color & 3, r->__rb_parent_color & 3,
                   phase, "color-lowbits");
        expect_u64((uint64_t)rb_parent_index(o, false),
                   (uint64_t)rb_parent_index(r, false), phase, "parent-index");
        expect_u64((uint64_t)tq_index_from_rb(o->rb_left),
                   (uint64_t)tq_index_from_rb(r->rb_left), phase, "left-index");
        expect_u64((uint64_t)tq_index_from_rb(o->rb_right),
                   (uint64_t)tq_index_from_rb(r->rb_right), phase, "right-index");
    }

    oiter = (struct timerqueue_node *)p->ohead.rb_root.rb_leftmost;
    riter = (struct timerqueue_node *)p->rhead.rb_root.rb_leftmost;
    while (oiter || riter) {
        expect_bool(oiter != NULL, riter != NULL, phase, "iterate-null-shape");
        if (!oiter || !riter || count > p->n)
            break;
        expect_u64((uint64_t)((struct test_tq_node *)oiter)->index,
                   (uint64_t)((struct test_tq_node *)riter)->index, phase, "iterate-index");
        expect_u64((uint64_t)oiter->expires, (uint64_t)riter->expires,
                   phase, "iterate-expiry");
        if (count) {
            checks++;
            if (oiter->expires < oprev)
                mismatch(phase, "oracle-expiry-order");
            checks++;
            if (riter->expires < rprev)
                mismatch(phase, "rust-expiry-order");
        }
        oprev = oiter->expires;
        rprev = riter->expires;
        oiter = timerqueue_iterate_next_oracle(oiter);
        riter = timerqueue_iterate_next(riter);
        count++;
    }
    expect_bool(count <= p->n, true, phase, "iterate-loop-free");
}

static void compare_linked_full(struct linked_pair *p, const char *phase)
{
    size_t i;
    struct rb_node_linked *oiter;
    struct rb_node_linked *riter;
    size_t count = 0;
    int64_t oprev = INT64_MIN, rprev = INT64_MIN;

    expect_u64(linked_index_from_rb(p->ohead.rb_root.rb_root.rb_node),
               linked_index_from_rb(p->rhead.rb_root.rb_root.rb_node), phase, "linked-root-index");
    expect_u64(linked_index_from_lrb(p->ohead.rb_root.rb_leftmost),
               linked_index_from_lrb(p->rhead.rb_root.rb_leftmost), phase, "linked-leftmost-index");

    for (i = 0; i < p->n; i++) {
        struct rb_node *o = &p->onodes[i].tq.node.node;
        struct rb_node *r = &p->rnodes[i].tq.node.node;
        expect_u64((uint64_t)p->onodes[i].tq.expires,
                   (uint64_t)p->rnodes[i].tq.expires, phase, "linked-expires");
        expect_u64(o->__rb_parent_color & 3, r->__rb_parent_color & 3,
                   phase, "linked-color-lowbits");
        expect_u64((uint64_t)rb_parent_index(o, true),
                   (uint64_t)rb_parent_index(r, true), phase, "linked-parent-index");
        expect_u64((uint64_t)linked_index_from_rb(o->rb_left),
                   (uint64_t)linked_index_from_rb(r->rb_left), phase, "linked-left-index");
        expect_u64((uint64_t)linked_index_from_rb(o->rb_right),
                   (uint64_t)linked_index_from_rb(r->rb_right), phase, "linked-right-index");
        expect_u64((uint64_t)linked_index_from_lrb(p->onodes[i].tq.node.prev),
                   (uint64_t)linked_index_from_lrb(p->rnodes[i].tq.node.prev),
                   phase, "linked-prev-index");
        expect_u64((uint64_t)linked_index_from_lrb(p->onodes[i].tq.node.next),
                   (uint64_t)linked_index_from_lrb(p->rnodes[i].tq.node.next),
                   phase, "linked-next-index");
    }

    oiter = p->ohead.rb_root.rb_leftmost;
    riter = p->rhead.rb_root.rb_leftmost;
    while (oiter || riter) {
        struct test_tq_linked_node *on;
        struct test_tq_linked_node *rn;
        expect_bool(oiter != NULL, riter != NULL, phase, "linked-chain-null-shape");
        if (!oiter || !riter || count > p->n)
            break;
        on = (struct test_tq_linked_node *)oiter;
        rn = (struct test_tq_linked_node *)riter;
        expect_u64((uint64_t)on->index, (uint64_t)rn->index, phase, "linked-chain-index");
        expect_u64((uint64_t)on->tq.expires, (uint64_t)rn->tq.expires,
                   phase, "linked-chain-expiry");
        if (count) {
            checks++;
            if (on->tq.expires < oprev)
                mismatch(phase, "oracle-linked-expiry-order");
            checks++;
            if (rn->tq.expires < rprev)
                mismatch(phase, "rust-linked-expiry-order");
        }
        oprev = on->tq.expires;
        rprev = rn->tq.expires;
        oiter = oiter->next;
        riter = riter->next;
        count++;
    }
    expect_bool(count <= p->n, true, phase, "linked-chain-loop-free");
}

static void normal_insert(struct normal_pair *p, size_t idx, int64_t expiry, const char *phase)
{
    bool ob, rb;
    p->onodes[idx].tq.expires = expiry;
    p->rnodes[idx].tq.expires = expiry;
    ob = timerqueue_add_oracle(&p->ohead, &p->onodes[idx].tq);
    rb = timerqueue_add(&p->rhead, &p->rnodes[idx].tq);
    expect_bool(ob, rb, phase, "add-return");
    p->active[idx] = true;
    compare_normal_full(p, phase);
}

static void normal_delete(struct normal_pair *p, size_t idx, const char *phase)
{
    bool ob, rb;
    ob = timerqueue_del_oracle(&p->ohead, &p->onodes[idx].tq);
    rb = timerqueue_del(&p->rhead, &p->rnodes[idx].tq);
    expect_bool(ob, rb, phase, "del-return");
    p->active[idx] = false;
    compare_normal_full(p, phase);
}

static void linked_insert(struct linked_pair *p, size_t idx, int64_t expiry, const char *phase)
{
    bool ob, rb;
    p->onodes[idx].tq.expires = expiry;
    p->rnodes[idx].tq.expires = expiry;
    ob = timerqueue_linked_add_oracle(&p->ohead, &p->onodes[idx].tq);
    rb = timerqueue_linked_add(&p->rhead, &p->rnodes[idx].tq);
    expect_bool(ob, rb, phase, "linked-add-return");
    p->active[idx] = true;
    compare_linked_full(p, phase);
}

static void linked_delete_underlying(struct linked_pair *p, size_t idx, const char *phase)
{
    bool ob, rb;
    /* timerqueue_linked_del is header-inline rather than part of the object
     * under test.  Use the shared pristine rb_erase_linked provider to create
     * deep remove/re-add states for validating timerqueue_linked_add.
     */
    ob = rb_erase_linked(&p->onodes[idx].tq.node, &p->ohead.rb_root);
    rb = rb_erase_linked(&p->rnodes[idx].tq.node, &p->rhead.rb_root);
    expect_bool(ob, rb, phase, "linked-underlying-del-return");
    p->active[idx] = false;
    compare_linked_full(p, phase);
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
        /* Rotate by one third: neither sorted nor a simple reversal. */
        for (i = 0; i < n; i++)
            order[i] = (i + n / 3) % n;
    }
}

static int64_t expiry_value(size_t i, int mode)
{
    static const int64_t edge[] = {
        INT64_MIN, INT64_MIN + 1, -4611686018427387904LL,
        -1000000000LL, -2, -1, 0, 1, 2,
        999999999LL, 4611686018427387903LL, INT64_MAX - 1, INT64_MAX,
    };
    uint64_t z;

    switch (mode) {
    case 0:
        return (int64_t)i;
    case 1:
        return (int64_t)(CAP - i);
    case 2:
        return edge[i % (sizeof(edge) / sizeof(edge[0]))];
    case 3:
        /* Dense equal-expiry groups. */
        return (int64_t)(i % 3) - 1;
    case 4:
        /* Exact same expiry for every node. */
        return 42;
    default:
        z = (i + 1) * 0x9e3779b97f4a7c15ULL;
        z ^= z >> 29;
        z *= 0xbf58476d1ce4e5b9ULL;
        return (int64_t)(z % 2001) - 1000;
    }
}

static void deterministic_normal_matrix(void)
{
    size_t order[CAP];
    int mode, kind;
    size_t n, i;

    for (mode = 0; mode < 6; mode++) {
        for (kind = 0; kind < 4; kind++) {
            struct normal_pair p;
            n = 7 + (size_t)(mode * 19 + kind * 5);
            normal_reset(&p, n);
            permutation(order, n, kind);
            for (i = 0; i < n; i++)
                normal_insert(&p, order[i], expiry_value(order[i], mode), "deterministic-normal-insert");

            /* Delete every third node first, then the rest in reverse.  This
             * covers cached-leftmost replacement, interior erase, final empty
             * queue state, and exact node-clearing after each deletion.
             */
            for (i = 0; i < n; i += 3)
                normal_delete(&p, order[i], "deterministic-normal-delete");
            for (i = n; i > 0; i--) {
                if ((i - 1) % 3)
                    normal_delete(&p, order[i - 1], "deterministic-normal-delete-rest");
            }
        }
    }
}

static void randomized_normal_interleavings(void)
{
    struct normal_pair p;
    size_t active_count = 0;
    unsigned int step;

    rng_state = 0x452821e638d01377ULL;
    normal_reset(&p, CAP);
    for (step = 0; step < 1800; step++) {
        size_t idx = rnd_below(CAP);
        uint64_t z = rnd64();
        int64_t expiry;

        switch (z % 6) {
        case 0: expiry = 0; break;
        case 1: expiry = INT64_MIN + (int64_t)(z % 5); break;
        case 2: expiry = INT64_MAX - (int64_t)(z % 5); break;
        case 3: expiry = (int64_t)(z % 7) - 3; break;
        default: expiry = (int64_t)(z % 5001) - 2500; break;
        }

        if (!p.active[idx] && (active_count < CAP / 3 || (z & 0x20))) {
            normal_insert(&p, idx, expiry, "random-normal-insert");
            active_count++;
        } else if (p.active[idx]) {
            normal_delete(&p, idx, "random-normal-delete");
            active_count--;
        }
    }
    while (active_count) {
        size_t idx = rnd_below(CAP);
        if (!p.active[idx])
            continue;
        normal_delete(&p, idx, "random-normal-drain");
        active_count--;
    }
}

static void deterministic_linked_matrix(void)
{
    size_t order[CAP];
    int mode, kind;
    size_t n, i;

    for (mode = 0; mode < 6; mode++) {
        for (kind = 0; kind < 4; kind++) {
            struct linked_pair p;
            n = 9 + (size_t)(mode * 17 + kind * 4);
            linked_reset(&p, n);
            permutation(order, n, kind);
            for (i = 0; i < n; i++)
                linked_insert(&p, order[i], expiry_value(order[i], mode), "deterministic-linked-insert");
        }
    }
}

static void randomized_linked_interleavings(void)
{
    struct linked_pair p;
    size_t active_count = 0;
    unsigned int step;

    rng_state = 0xbf58476d1ce4e5b9ULL;
    linked_reset(&p, CAP);
    for (step = 0; step < 1500; step++) {
        size_t idx = rnd_below(CAP);
        uint64_t z = rnd64();
        int64_t expiry = (z & 0x10) ? (int64_t)(z % 5) - 2 :
                          (int64_t)(z % 4001) - 2000;

        if (!p.active[idx] && (active_count < CAP / 3 || (z & 0x40))) {
            linked_insert(&p, idx, expiry, "random-linked-insert");
            active_count++;
        } else if (p.active[idx]) {
            linked_delete_underlying(&p, idx, "random-linked-delete");
            active_count--;
        }
    }
    while (active_count) {
        size_t idx = rnd_below(CAP);
        if (!p.active[idx])
            continue;
        linked_delete_underlying(&p, idx, "random-linked-drain");
        active_count--;
    }
}

static void same_expiry_focused(void)
{
    struct normal_pair p;
    struct linked_pair lp;
    size_t i;

    normal_reset(&p, 96);
    linked_reset(&lp, 96);

    /* Insert three blocks of identical expirations in an order that creates
     * dense equal-key right descents and subsequent rotations.  Complete
     * topology comparison is the exact ordering oracle; no approximate stable
     * ordering assumption is made.
     */
    for (i = 0; i < 32; i++) {
        normal_insert(&p, i, 1000, "same-expiry-normal-a");
        linked_insert(&lp, i, 1000, "same-expiry-linked-a");
    }
    for (i = 32; i < 64; i++) {
        normal_insert(&p, i, -1000, "same-expiry-normal-b");
        linked_insert(&lp, i, -1000, "same-expiry-linked-b");
    }
    for (i = 64; i < 96; i++) {
        normal_insert(&p, i, 0, "same-expiry-normal-c");
        linked_insert(&lp, i, 0, "same-expiry-linked-c");
    }
    for (i = 0; i < 96; i += 5)
        normal_delete(&p, i, "same-expiry-delete");
}

int main(void)
{
    deterministic_normal_matrix();
    randomized_normal_interleavings();
    deterministic_linked_matrix();
    randomized_linked_interleavings();
    same_expiry_focused();

    printf("timerqueue differential: checks=%llu failures=%llu\n",
           (unsigned long long)checks, (unsigned long long)failures);
    return failures ? 1 : 0;
}
