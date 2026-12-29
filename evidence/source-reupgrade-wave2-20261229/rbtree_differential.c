// SPDX-License-Identifier: GPL-2.0-only
/* Host-only adversarial differential harness for lib/rbtree.  It executes the
 * renamed pristine C oracle object and the genuine Rust object on identical
 * intrusive-tree inputs and compares complete logical topology, colors,
 * traversal order, replacement behavior, postorder behavior, augmented
 * rotation callback streams and values, erase-during-iteration patterns, and
 * the linked-node erase API.  Validation-only tooling; not part of the kernel
 * build.
 */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define CAP 192U
#define EVENT_CAP 4096U

struct rb_node {
    unsigned long __rb_parent_color;
    struct rb_node *rb_right;
    struct rb_node *rb_left;
};

struct rb_root {
    struct rb_node *rb_node;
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

typedef void (*augment_rotate_fn)(struct rb_node *old, struct rb_node *new);

extern void rb_insert_color_oracle(struct rb_node *node, struct rb_root *root);
extern void rb_erase_oracle(struct rb_node *node, struct rb_root *root);
extern bool rb_erase_linked_oracle(struct rb_node_linked *node, struct rb_root_linked *root);
extern void __rb_insert_augmented_oracle(struct rb_node *node, struct rb_root *root,
                                         augment_rotate_fn rotate);
extern void __rb_erase_color_oracle(struct rb_node *parent, struct rb_root *root,
                                    augment_rotate_fn rotate);
extern struct rb_node *rb_next_oracle(const struct rb_node *node);
extern struct rb_node *rb_prev_oracle(const struct rb_node *node);
extern void rb_replace_node_oracle(struct rb_node *victim, struct rb_node *new,
                                   struct rb_root *root);
extern void rb_replace_node_rcu_oracle(struct rb_node *victim, struct rb_node *new,
                                       struct rb_root *root);
extern struct rb_node *rb_next_postorder_oracle(const struct rb_node *node);
extern struct rb_node *rb_first_postorder_oracle(const struct rb_root *root);

extern void rb_insert_color(struct rb_node *node, struct rb_root *root);
extern void rb_erase(struct rb_node *node, struct rb_root *root);
extern bool rb_erase_linked(struct rb_node_linked *node, struct rb_root_linked *root);
extern void __rb_insert_augmented(struct rb_node *node, struct rb_root *root,
                                  augment_rotate_fn rotate);
extern void __rb_erase_color(struct rb_node *parent, struct rb_root *root,
                             augment_rotate_fn rotate);
extern struct rb_node *rb_next(const struct rb_node *node);
extern struct rb_node *rb_prev(const struct rb_node *node);
extern void rb_replace_node(struct rb_node *victim, struct rb_node *new,
                            struct rb_root *root);
extern void rb_replace_node_rcu(struct rb_node *victim, struct rb_node *new,
                                struct rb_root *root);
extern struct rb_node *rb_next_postorder(const struct rb_node *node);
extern struct rb_node *rb_first_postorder(const struct rb_root *root);

struct implementation {
    const char *name;
    void (*insert_color)(struct rb_node *, struct rb_root *);
    void (*erase)(struct rb_node *, struct rb_root *);
    bool (*erase_linked)(struct rb_node_linked *, struct rb_root_linked *);
    void (*insert_augmented)(struct rb_node *, struct rb_root *, augment_rotate_fn);
    void (*erase_color)(struct rb_node *, struct rb_root *, augment_rotate_fn);
    struct rb_node *(*next)(const struct rb_node *);
    struct rb_node *(*prev)(const struct rb_node *);
    void (*replace)(struct rb_node *, struct rb_node *, struct rb_root *);
    void (*replace_rcu)(struct rb_node *, struct rb_node *, struct rb_root *);
    struct rb_node *(*next_postorder)(const struct rb_node *);
    struct rb_node *(*first_postorder)(const struct rb_root *);
};

static const struct implementation oracle_impl = {
    "oracle",
    rb_insert_color_oracle,
    rb_erase_oracle,
    rb_erase_linked_oracle,
    __rb_insert_augmented_oracle,
    __rb_erase_color_oracle,
    rb_next_oracle,
    rb_prev_oracle,
    rb_replace_node_oracle,
    rb_replace_node_rcu_oracle,
    rb_next_postorder_oracle,
    rb_first_postorder_oracle,
};

static const struct implementation rust_impl = {
    "rust",
    rb_insert_color,
    rb_erase,
    rb_erase_linked,
    __rb_insert_augmented,
    __rb_erase_color,
    rb_next,
    rb_prev,
    rb_replace_node,
    rb_replace_node_rcu,
    rb_next_postorder,
    rb_first_postorder,
};

struct test_node {
    struct rb_node rb;
    uint32_t key;
    uint32_t val;
    uint32_t augmented;
    int index;
};

struct tree_pair {
    struct test_node onodes[CAP];
    struct test_node rnodes[CAP];
    struct rb_root oroot;
    struct rb_root rroot;
    bool active[CAP];
    size_t n;
};

static uint64_t checks;
static uint64_t failures;

static void mismatch(const char *phase, const char *what)
{
    if (failures < 30)
        fprintf(stderr, "rbtree mismatch: phase=%s what=%s\n", phase, what);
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

static struct test_node *tn_from_rb(struct rb_node *rb)
{
    return (struct test_node *)rb;
}

static int rb_index(struct rb_node *rb)
{
    if (!rb)
        return -1;
    return tn_from_rb(rb)->index;
}

static struct rb_node *rb_parent_raw(struct rb_node *rb)
{
    return (struct rb_node *)(rb->__rb_parent_color & ~3UL);
}

static int rb_parent_index(struct rb_node *rb)
{
    return rb_index(rb_parent_raw(rb));
}

static void rb_link_node_host(struct rb_node *node, struct rb_node *parent,
                              struct rb_node **link)
{
    node->__rb_parent_color = (unsigned long)parent;
    node->rb_left = NULL;
    node->rb_right = NULL;
    *link = node;
}

static struct rb_node *rb_first_host(const struct rb_root *root)
{
    struct rb_node *n = root->rb_node;
    if (!n)
        return NULL;
    while (n->rb_left)
        n = n->rb_left;
    return n;
}

static struct rb_node *rb_last_host(const struct rb_root *root)
{
    struct rb_node *n = root->rb_node;
    if (!n)
        return NULL;
    while (n->rb_right)
        n = n->rb_right;
    return n;
}

static void insert_plain_one(const struct implementation *impl, struct rb_root *root,
                             struct test_node *nodes, size_t idx)
{
    struct test_node *node = &nodes[idx];
    struct rb_node **link = &root->rb_node;
    struct rb_node *parent = NULL;

    while (*link) {
        struct test_node *cur = tn_from_rb(*link);
        parent = *link;
        if (node->key < cur->key)
            link = &(*link)->rb_left;
        else
            link = &(*link)->rb_right;
    }
    rb_link_node_host(&node->rb, parent, link);
    impl->insert_color(&node->rb, root);
}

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

static void event_reset(unsigned int stream)
{
    event_streams[stream].len = 0;
}

static void event_log(uint8_t kind, const struct rb_node *a, const struct rb_node *b)
{
    struct event_stream *stream = &event_streams[active_event_stream];
    if (stream->len < EVENT_CAP) {
        stream->events[stream->len].kind = kind;
        stream->events[stream->len].a = a ? tn_from_rb((struct rb_node *)a)->index : -1;
        stream->events[stream->len].b = b ? tn_from_rb((struct rb_node *)b)->index : -1;
        stream->len++;
    }
}

static void compare_event_streams(const char *phase)
{
    size_t i;
    expect_u64(event_streams[0].len, event_streams[1].len, phase, "augment-event-count");
    if (event_streams[0].len != event_streams[1].len)
        return;
    for (i = 0; i < event_streams[0].len; i++) {
        expect_u64(event_streams[0].events[i].kind, event_streams[1].events[i].kind,
                   phase, "augment-event-kind");
        expect_u64(event_streams[0].events[i].a, event_streams[1].events[i].a,
                   phase, "augment-event-a");
        expect_u64(event_streams[0].events[i].b, event_streams[1].events[i].b,
                   phase, "augment-event-b");
    }
}

static bool augment_compute(struct test_node *node, bool exit)
{
    uint32_t max = node->val;
    struct test_node *child;

    if (node->rb.rb_left) {
        child = tn_from_rb(node->rb.rb_left);
        if (child->augmented > max)
            max = child->augmented;
    }
    if (node->rb.rb_right) {
        child = tn_from_rb(node->rb.rb_right);
        if (child->augmented > max)
            max = child->augmented;
    }
    if (exit && node->augmented == max)
        return true;
    node->augmented = max;
    return false;
}

static void augment_propagate(struct rb_node *rb, struct rb_node *stop)
{
    event_log('P', rb, stop);
    while (rb != stop) {
        struct test_node *node = tn_from_rb(rb);
        if (augment_compute(node, true))
            break;
        rb = rb_parent_raw(rb);
    }
}

static void augment_copy(struct rb_node *old, struct rb_node *new)
{
    event_log('C', old, new);
    tn_from_rb(new)->augmented = tn_from_rb(old)->augmented;
}

static void augment_rotate(struct rb_node *old, struct rb_node *new)
{
    event_log('R', old, new);
    tn_from_rb(new)->augmented = tn_from_rb(old)->augmented;
    augment_compute(tn_from_rb(old), false);
}

static void rb_change_child_host(struct rb_node *old, struct rb_node *new,
                                 struct rb_node *parent, struct rb_root *root)
{
    if (parent) {
        if (parent->rb_left == old)
            parent->rb_left = new;
        else
            parent->rb_right = new;
    } else {
        root->rb_node = new;
    }
}

/* Exact host transcription of the upstream header-inline erase shape, with the
 * harness augmented callbacks.  The out-of-line rebalancing entry under test
 * is selected only after this common shape computation.
 */
static struct rb_node *erase_augmented_shape(struct rb_node *node, struct rb_root *root)
{
    struct rb_node *child = node->rb_right;
    struct rb_node *tmp = node->rb_left;
    struct rb_node *parent, *rebalance;
    unsigned long pc;

    if (!tmp) {
        pc = node->__rb_parent_color;
        parent = (struct rb_node *)(pc & ~3UL);
        rb_change_child_host(node, child, parent, root);
        if (child) {
            child->__rb_parent_color = pc;
            rebalance = NULL;
        } else {
            rebalance = (pc & 1) ? parent : NULL;
        }
        tmp = parent;
    } else if (!child) {
        tmp->__rb_parent_color = pc = node->__rb_parent_color;
        parent = (struct rb_node *)(pc & ~3UL);
        rb_change_child_host(node, tmp, parent, root);
        rebalance = NULL;
        tmp = parent;
    } else {
        struct rb_node *successor = child, *child2;

        tmp = child->rb_left;
        if (!tmp) {
            parent = successor;
            child2 = successor->rb_right;
            augment_copy(node, successor);
        } else {
            do {
                parent = successor;
                successor = tmp;
                tmp = tmp->rb_left;
            } while (tmp);
            child2 = successor->rb_right;
            parent->rb_left = child2;
            successor->rb_right = child;
            child->__rb_parent_color = (child->__rb_parent_color & 1) + (unsigned long)successor;
            augment_copy(node, successor);
            augment_propagate(parent, successor);
        }

        tmp = node->rb_left;
        successor->rb_left = tmp;
        tmp->__rb_parent_color = (tmp->__rb_parent_color & 1) + (unsigned long)successor;

        pc = node->__rb_parent_color;
        tmp = (struct rb_node *)(pc & ~3UL);
        rb_change_child_host(node, successor, tmp, root);

        if (child2) {
            child2->__rb_parent_color = (unsigned long)parent + 1;
            rebalance = NULL;
        } else {
            rebalance = (successor->__rb_parent_color & 1) ? parent : NULL;
        }
        successor->__rb_parent_color = pc;
        tmp = successor;
    }

    augment_propagate(tmp, NULL);
    return rebalance;
}

static void erase_augmented_one(const struct implementation *impl, struct rb_root *root,
                                struct test_node *nodes, size_t idx)
{
    struct rb_node *rebalance = erase_augmented_shape(&nodes[idx].rb, root);
    if (rebalance)
        impl->erase_color(rebalance, root, augment_rotate);
}

static void insert_augmented_one(const struct implementation *impl, struct rb_root *root,
                                 struct test_node *nodes, size_t idx)
{
    struct test_node *node = &nodes[idx];
    struct rb_node **link = &root->rb_node;
    struct rb_node *parent = NULL;

    while (*link) {
        struct test_node *cur = tn_from_rb(*link);
        parent = *link;
        if (cur->augmented < node->val)
            cur->augmented = node->val;
        if (node->key < cur->key)
            link = &(*link)->rb_left;
        else
            link = &(*link)->rb_right;
    }

    node->augmented = node->val;
    rb_link_node_host(&node->rb, parent, link);
    impl->insert_augmented(&node->rb, root, augment_rotate);
}

static void reset_pair(struct tree_pair *pair, size_t n, uint32_t key_mask)
{
    size_t i;
    memset(pair, 0, sizeof(*pair));
    pair->n = n;
    for (i = 0; i < n; i++) {
        uint64_t z = (i + 1) * 0x9e3779b97f4a7c15ULL;
        z ^= z >> 29;
        z *= 0xbf58476d1ce4e5b9ULL;
        z ^= z >> 32;
        pair->onodes[i].key = (uint32_t)z & key_mask;
        pair->rnodes[i].key = pair->onodes[i].key;
        pair->onodes[i].val = (uint32_t)(z >> 32);
        pair->rnodes[i].val = pair->onodes[i].val;
        pair->onodes[i].augmented = pair->onodes[i].val;
        pair->rnodes[i].augmented = pair->rnodes[i].val;
        pair->onodes[i].index = (int)i;
        pair->rnodes[i].index = (int)i;
    }
}

static void compare_raw_nodes(struct tree_pair *pair, const char *phase)
{
    size_t i;
    expect_u64(rb_index(pair->oroot.rb_node), rb_index(pair->rroot.rb_node), phase, "root-index");
    for (i = 0; i < pair->n; i++) {
        struct rb_node *o = &pair->onodes[i].rb;
        struct rb_node *r = &pair->rnodes[i].rb;
        expect_u64(pair->onodes[i].key, pair->rnodes[i].key, phase, "key");
        expect_u64(pair->onodes[i].val, pair->rnodes[i].val, phase, "val");
        expect_u64(pair->onodes[i].augmented, pair->rnodes[i].augmented, phase, "augmented");
        expect_u64(o->__rb_parent_color & 3, r->__rb_parent_color & 3, phase, "color-lowbits");
        expect_u64(rb_parent_index(o), rb_parent_index(r), phase, "parent-index");
        expect_u64(rb_index(o->rb_left), rb_index(r->rb_left), phase, "left-index");
        expect_u64(rb_index(o->rb_right), rb_index(r->rb_right), phase, "right-index");
    }
}

static void compare_forward_sequences(struct tree_pair *pair, const char *phase)
{
    struct rb_node *o = rb_first_host(&pair->oroot);
    struct rb_node *r = rb_first_host(&pair->rroot);
    size_t count = 0;

    while (o || r) {
        expect_bool(o != NULL, r != NULL, phase, "forward-null-shape");
        if (!o || !r || count > pair->n)
            break;
        expect_u64(rb_index(o), rb_index(r), phase, "forward-index");
        expect_u64(tn_from_rb(o)->key, tn_from_rb(r)->key, phase, "forward-key");
        o = oracle_impl.next(o);
        r = rust_impl.next(r);
        count++;
    }
    expect_bool(count <= pair->n, true, phase, "forward-loop-free");
}

static void compare_backward_sequences(struct tree_pair *pair, const char *phase)
{
    struct rb_node *o = rb_last_host(&pair->oroot);
    struct rb_node *r = rb_last_host(&pair->rroot);
    size_t count = 0;

    while (o || r) {
        expect_bool(o != NULL, r != NULL, phase, "backward-null-shape");
        if (!o || !r || count > pair->n)
            break;
        expect_u64(rb_index(o), rb_index(r), phase, "backward-index");
        expect_u64(tn_from_rb(o)->key, tn_from_rb(r)->key, phase, "backward-key");
        o = oracle_impl.prev(o);
        r = rust_impl.prev(r);
        count++;
    }
    expect_bool(count <= pair->n, true, phase, "backward-loop-free");
}

static void compare_postorder_sequences(struct tree_pair *pair, const char *phase)
{
    struct rb_node *o = oracle_impl.first_postorder(&pair->oroot);
    struct rb_node *r = rust_impl.first_postorder(&pair->rroot);
    size_t count = 0;

    while (o || r) {
        expect_bool(o != NULL, r != NULL, phase, "postorder-null-shape");
        if (!o || !r || count > pair->n)
            break;
        expect_u64(rb_index(o), rb_index(r), phase, "postorder-index");
        o = oracle_impl.next_postorder(o);
        r = rust_impl.next_postorder(r);
        count++;
    }
    expect_bool(count <= pair->n, true, phase, "postorder-loop-free");
}

static bool validate_augmented_node(struct test_node *nodes, struct rb_node *rb,
                                    const char *phase, const char *implname)
{
    struct test_node *node;
    uint32_t max;
    bool ok = true;

    if (!rb)
        return true;
    node = tn_from_rb(rb);
    if (!validate_augmented_node(nodes, rb->rb_left, phase, implname))
        ok = false;
    if (!validate_augmented_node(nodes, rb->rb_right, phase, implname))
        ok = false;
    max = node->val;
    if (rb->rb_left && tn_from_rb(rb->rb_left)->augmented > max)
        max = tn_from_rb(rb->rb_left)->augmented;
    if (rb->rb_right && tn_from_rb(rb->rb_right)->augmented > max)
        max = tn_from_rb(rb->rb_right)->augmented;
    checks++;
    if (node->augmented != max) {
        mismatch(phase, implname);
        ok = false;
    }
    return ok;
}

static void compare_full(struct tree_pair *pair, const char *phase, bool augmented)
{
    compare_raw_nodes(pair, phase);
    compare_forward_sequences(pair, phase);
    compare_backward_sequences(pair, phase);
    compare_postorder_sequences(pair, phase);
    if (augmented) {
        (void)validate_augmented_node(pair->onodes, pair->oroot.rb_node, phase, "oracle-augment");
        (void)validate_augmented_node(pair->rnodes, pair->rroot.rb_node, phase, "rust-augment");
    }
}

static void insert_plain_pair(struct tree_pair *pair, size_t idx, const char *phase)
{
    insert_plain_one(&oracle_impl, &pair->oroot, pair->onodes, idx);
    insert_plain_one(&rust_impl, &pair->rroot, pair->rnodes, idx);
    pair->active[idx] = true;
    compare_full(pair, phase, false);
}

static void erase_plain_pair(struct tree_pair *pair, size_t idx, const char *phase)
{
    oracle_impl.erase(&pair->onodes[idx].rb, &pair->oroot);
    rust_impl.erase(&pair->rnodes[idx].rb, &pair->rroot);
    pair->active[idx] = false;
    compare_full(pair, phase, false);
}

static void replace_pair(struct tree_pair *pair, size_t victim, size_t repl,
                         bool rcu, const char *phase)
{
    uint32_t key = pair->onodes[victim].key;
    pair->onodes[repl].key = key;
    pair->rnodes[repl].key = key;
    pair->onodes[repl].val = pair->onodes[victim].val ^ 0x5a5a5a5aU;
    pair->rnodes[repl].val = pair->onodes[repl].val;
    pair->onodes[repl].augmented = pair->onodes[repl].val;
    pair->rnodes[repl].augmented = pair->rnodes[repl].val;
    if (rcu) {
        oracle_impl.replace_rcu(&pair->onodes[victim].rb, &pair->onodes[repl].rb, &pair->oroot);
        rust_impl.replace_rcu(&pair->rnodes[victim].rb, &pair->rnodes[repl].rb, &pair->rroot);
    } else {
        oracle_impl.replace(&pair->onodes[victim].rb, &pair->onodes[repl].rb, &pair->oroot);
        rust_impl.replace(&pair->rnodes[victim].rb, &pair->rnodes[repl].rb, &pair->rroot);
    }
    pair->active[victim] = false;
    pair->active[repl] = true;
    compare_full(pair, phase, false);
}

static void insert_augmented_pair(struct tree_pair *pair, size_t idx, const char *phase)
{
    active_event_stream = 0;
    event_reset(0);
    insert_augmented_one(&oracle_impl, &pair->oroot, pair->onodes, idx);
    active_event_stream = 1;
    event_reset(1);
    insert_augmented_one(&rust_impl, &pair->rroot, pair->rnodes, idx);
    pair->active[idx] = true;
    compare_event_streams(phase);
    compare_full(pair, phase, true);
}

static void erase_augmented_pair(struct tree_pair *pair, size_t idx, const char *phase)
{
    active_event_stream = 0;
    event_reset(0);
    erase_augmented_one(&oracle_impl, &pair->oroot, pair->onodes, idx);
    active_event_stream = 1;
    event_reset(1);
    erase_augmented_one(&rust_impl, &pair->rroot, pair->rnodes, idx);
    pair->active[idx] = false;
    compare_event_streams(phase);
    compare_full(pair, phase, true);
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
        size_t pos = 0;
        size_t k;
        size_t tmp[CAP];
        for (k = 0; k < n; k += 2)
            tmp[pos++] = order[k];
        for (k = 1; k < n; k += 2)
            tmp[pos++] = order[k];
        for (k = 0; k < n; k++)
            order[k] = tmp[k];
    }
}

static void apply_key_pattern(struct tree_pair *pair, int pattern)
{
    size_t i;
    for (i = 0; i < pair->n; i++) {
        uint32_t key;
        switch (pattern) {
        case 0:
            key = (uint32_t)i;
            break;
        case 1:
            key = (uint32_t)(pair->n - i);
            break;
        case 2:
            key = (uint32_t)((i % 7) * 3 + (i / 7));
            break;
        case 3:
            key = (uint32_t)(i % 3);
            break;
        default:
            key = (uint32_t)((i * 37) % (pair->n * 2 + 5));
            break;
        }
        pair->onodes[i].key = key;
        pair->rnodes[i].key = key;
    }
}

static void deterministic_plain_matrix(void)
{
    static const size_t sizes[] = { 1, 2, 3, 4, 5, 7, 8, 16, 31, 64 };
    size_t order[CAP];
    size_t si, i, j;
    int pattern, erase_kind;

    for (si = 0; si < sizeof(sizes) / sizeof(sizes[0]); si++) {
        for (pattern = 0; pattern < 5; pattern++) {
            for (erase_kind = 0; erase_kind < 4; erase_kind++) {
                struct tree_pair pair;
                reset_pair(&pair, sizes[si], UINT32_MAX);
                apply_key_pattern(&pair, pattern);
                for (i = 0; i < pair.n; i++)
                    insert_plain_pair(&pair, i, "deterministic-insert");
                permutation(order, pair.n, erase_kind);
                for (j = 0; j < pair.n; j++)
                    erase_plain_pair(&pair, order[j], "deterministic-erase");
            }
        }
    }
}

static int choose_index_by_state(struct tree_pair *pair, bool active, uint32_t entropy)
{
    size_t count = 0;
    size_t want;
    size_t i;

    for (i = 0; i < pair->n; i++) {
        if (pair->active[i] == active)
            count++;
    }
    if (!count)
        return -1;
    want = entropy % count;
    for (i = 0; i < pair->n; i++) {
        if (pair->active[i] == active) {
            if (!want--)
                return (int)i;
        }
    }
    return -1;
}

static void randomized_plain_interleavings(void)
{
    unsigned int seed;

    for (seed = 0; seed < 5; seed++) {
        struct tree_pair pair;
        unsigned int step;
        reset_pair(&pair, 160, 63);
        rng_state = 0x123456789abcdefULL + seed * 0x100000001b3ULL;
        for (step = 0; step < 850; step++) {
            uint32_t op = rnd_below(100);
            if (op < 43) {
                int idx = choose_index_by_state(&pair, false, rnd_below(1000));
                if (idx >= 0)
                    insert_plain_pair(&pair, (size_t)idx, "random-insert");
            } else if (op < 78) {
                int idx = choose_index_by_state(&pair, true, rnd_below(1000));
                if (idx >= 0)
                    erase_plain_pair(&pair, (size_t)idx, "random-erase");
            } else if (op < 94) {
                int victim = choose_index_by_state(&pair, true, rnd_below(1000));
                int repl = choose_index_by_state(&pair, false, rnd_below(1000));
                if (victim >= 0 && repl >= 0)
                    replace_pair(&pair, (size_t)victim, (size_t)repl, op >= 86,
                                 "random-replace");
            } else {
                compare_full(&pair, "random-iteration-scan", false);
            }
        }
        for (;;) {
            int idx = choose_index_by_state(&pair, true, rnd_below(1000));
            if (idx < 0)
                break;
            erase_plain_pair(&pair, (size_t)idx, "random-drain");
        }
    }
}

static void erase_during_iteration_patterns(void)
{
    struct tree_pair pair;
    size_t i;
    struct rb_node *o, *r;

    reset_pair(&pair, 128, 127);
    rng_state = 0xfeedface12345ULL;
    for (i = 0; i < pair.n; i++)
        insert_plain_pair(&pair, i, "iteration-setup");

    o = rb_first_host(&pair.oroot);
    r = rb_first_host(&pair.rroot);
    while (o && r) {
        struct rb_node *on = oracle_impl.next(o);
        struct rb_node *rn = rust_impl.next(r);
        int oi = rb_index(o);
        int ri = rb_index(r);
        expect_u64(oi, ri, "erase-during-forward", "cursor-index");
        if (oi >= 0 && (tn_from_rb(o)->key & 1)) {
            oracle_impl.erase(o, &pair.oroot);
            rust_impl.erase(r, &pair.rroot);
            pair.active[oi] = false;
            compare_full(&pair, "erase-during-forward-step", false);
        }
        o = on;
        r = rn;
    }

    o = rb_last_host(&pair.oroot);
    r = rb_last_host(&pair.rroot);
    while (o && r) {
        struct rb_node *op = oracle_impl.prev(o);
        struct rb_node *rp = rust_impl.prev(r);
        int oi = rb_index(o);
        int ri = rb_index(r);
        expect_u64(oi, ri, "erase-during-backward", "cursor-index");
        if (oi >= 0 && !(tn_from_rb(o)->key & 1)) {
            oracle_impl.erase(o, &pair.oroot);
            rust_impl.erase(r, &pair.rroot);
            pair.active[oi] = false;
            compare_full(&pair, "erase-during-backward-step", false);
        }
        o = op;
        r = rp;
    }
}

static void deterministic_augmented_deep(void)
{
    size_t i;
    int pattern;

    for (pattern = 0; pattern < 3; pattern++) {
        struct tree_pair pair;
        reset_pair(&pair, 128, pattern == 2 ? 7 : UINT32_MAX);
        if (pattern == 0) {
            for (i = 0; i < pair.n; i++) {
                pair.onodes[i].key = (uint32_t)i;
                pair.rnodes[i].key = (uint32_t)i;
            }
        } else if (pattern == 1) {
            for (i = 0; i < pair.n; i++) {
                pair.onodes[i].key = (uint32_t)(pair.n - i);
                pair.rnodes[i].key = (uint32_t)(pair.n - i);
            }
        }
        for (i = 0; i < pair.n; i++)
            insert_augmented_pair(&pair, i, "augmented-deep-insert");
        for (i = 0; i < pair.n; i++)
            erase_augmented_pair(&pair, (i * 37 + pattern * 11) % pair.n,
                                 "augmented-deep-erase");
    }
}

static void randomized_augmented_interleavings(void)
{
    unsigned int seed;

    for (seed = 0; seed < 4; seed++) {
        struct tree_pair pair;
        unsigned int step;
        reset_pair(&pair, 160, 47);
        rng_state = 0xabcdef1234567ULL + seed * 0x9e3779b9ULL;
        for (step = 0; step < 650; step++) {
            if (rnd_below(100) < 48) {
                int idx = choose_index_by_state(&pair, false, rnd_below(1000));
                if (idx >= 0)
                    insert_augmented_pair(&pair, (size_t)idx, "augmented-random-insert");
            } else {
                int idx = choose_index_by_state(&pair, true, rnd_below(1000));
                if (idx >= 0)
                    erase_augmented_pair(&pair, (size_t)idx, "augmented-random-erase");
            }
        }
        for (;;) {
            int idx = choose_index_by_state(&pair, true, rnd_below(1000));
            if (idx < 0)
                break;
            erase_augmented_pair(&pair, (size_t)idx, "augmented-random-drain");
        }
    }
}

static size_t postorder_invalidate_run(const struct implementation *impl,
                                       struct rb_root *root, int *out, size_t cap)
{
    struct rb_node *rb = impl->first_postorder(root);
    size_t count = 0;

    while (rb && count < cap) {
        struct rb_node *next = impl->next_postorder(rb);
        out[count++] = rb_index(rb);
        memset(rb, 0, sizeof(*rb));
        rb = next;
    }
    return count;
}

static void postorder_invalidation_pattern(void)
{
    struct tree_pair pair;
    int oseq[CAP], rseq[CAP];
    size_t ocount, rcount, i;

    reset_pair(&pair, 96, 31);
    rng_state = 0x1122334455667788ULL;
    for (i = 0; i < pair.n; i++) {
        insert_plain_one(&oracle_impl, &pair.oroot, pair.onodes, i);
        insert_plain_one(&rust_impl, &pair.rroot, pair.rnodes, i);
        pair.active[i] = true;
    }
    ocount = postorder_invalidate_run(&oracle_impl, &pair.oroot, oseq, CAP);
    rcount = postorder_invalidate_run(&rust_impl, &pair.rroot, rseq, CAP);
    expect_u64(ocount, rcount, "postorder-invalidate", "count");
    expect_u64(ocount, pair.n, "postorder-invalidate", "complete-count");
    for (i = 0; i < ocount && i < rcount; i++)
        expect_u64(oseq[i], rseq[i], "postorder-invalidate", "sequence");
}

struct linked_test_node {
    struct rb_node_linked link;
    uint32_t key;
    int index;
};

struct linked_pair {
    struct linked_test_node onodes[CAP];
    struct linked_test_node rnodes[CAP];
    struct rb_root_linked oroot;
    struct rb_root_linked rroot;
    bool active[CAP];
    size_t n;
};

static struct linked_test_node *ln_from_rb(struct rb_node *rb)
{
    return (struct linked_test_node *)rb;
}

static struct linked_test_node *ln_from_link(struct rb_node_linked *link)
{
    return (struct linked_test_node *)link;
}

static int linked_rb_index(struct rb_node *rb)
{
    if (!rb)
        return -1;
    return ln_from_rb(rb)->index;
}

static int linked_link_index(struct rb_node_linked *link)
{
    if (!link)
        return -1;
    return ln_from_link(link)->index;
}

static void rb_link_linked_node_host(struct rb_node *node, struct rb_node *parent,
                                     struct rb_node **link)
{
    struct rb_node_linked *nnew = (struct rb_node_linked *)node;
    struct rb_node_linked *npar = (struct rb_node_linked *)parent;

    if (!parent)
        return;
    if (link == &parent->rb_left) {
        nnew->prev = npar->prev;
        nnew->next = npar;
        npar->prev = nnew;
        if (nnew->prev)
            nnew->prev->next = nnew;
    } else {
        nnew->next = npar->next;
        nnew->prev = npar;
        npar->next = nnew;
        if (nnew->next)
            nnew->next->prev = nnew;
    }
}

static bool linked_add_one(const struct implementation *impl, struct rb_root_linked *root,
                           struct linked_test_node *node)
{
    struct rb_node **link = &root->rb_root.rb_node;
    struct rb_node *parent = NULL;

    while (*link) {
        parent = *link;
        if (node->key < ln_from_rb(parent)->key)
            link = &parent->rb_left;
        else
            link = &parent->rb_right;
    }

    rb_link_linked_node_host(&node->link.node, parent, link);
    rb_link_node_host(&node->link.node, parent, link);
    impl->insert_color(&node->link.node, &root->rb_root);
    if (!node->link.prev)
        root->rb_leftmost = &node->link;
    return !node->link.prev;
}

static void reset_linked_pair(struct linked_pair *pair, size_t n, uint32_t mask)
{
    size_t i;
    memset(pair, 0, sizeof(*pair));
    pair->n = n;
    for (i = 0; i < n; i++) {
        uint32_t key = (uint32_t)((i * 73 + 19) & mask);
        pair->onodes[i].key = key;
        pair->rnodes[i].key = key;
        pair->onodes[i].index = (int)i;
        pair->rnodes[i].index = (int)i;
    }
}

static void compare_linked_pair(struct linked_pair *pair, const char *phase)
{
    size_t i;
    struct rb_node_linked *o, *r;
    size_t count = 0;

    expect_u64(linked_rb_index(pair->oroot.rb_root.rb_node),
               linked_rb_index(pair->rroot.rb_root.rb_node), phase, "linked-rb-root");
    expect_u64(linked_link_index(pair->oroot.rb_leftmost),
               linked_link_index(pair->rroot.rb_leftmost), phase, "linked-leftmost");
    for (i = 0; i < pair->n; i++) {
        struct rb_node *orb = &pair->onodes[i].link.node;
        struct rb_node *rrb = &pair->rnodes[i].link.node;
        struct rb_node_linked *ol = &pair->onodes[i].link;
        struct rb_node_linked *rl = &pair->rnodes[i].link;
        expect_u64(orb->__rb_parent_color & 3, rrb->__rb_parent_color & 3, phase, "linked-color");
        expect_u64(linked_rb_index((struct rb_node *)(orb->__rb_parent_color & ~3UL)),
                   linked_rb_index((struct rb_node *)(rrb->__rb_parent_color & ~3UL)),
                   phase, "linked-parent");
        expect_u64(linked_rb_index(orb->rb_left), linked_rb_index(rrb->rb_left),
                   phase, "linked-left");
        expect_u64(linked_rb_index(orb->rb_right), linked_rb_index(rrb->rb_right),
                   phase, "linked-right");
        expect_u64(linked_link_index(ol->prev), linked_link_index(rl->prev),
                   phase, "linked-prev");
        expect_u64(linked_link_index(ol->next), linked_link_index(rl->next),
                   phase, "linked-next");
    }

    o = pair->oroot.rb_leftmost;
    r = pair->rroot.rb_leftmost;
    while (o || r) {
        expect_bool(o != NULL, r != NULL, phase, "linked-chain-shape");
        if (!o || !r || count > pair->n)
            break;
        expect_u64(linked_link_index(o), linked_link_index(r), phase, "linked-chain-index");
        expect_u64(ln_from_link(o)->key, ln_from_link(r)->key, phase, "linked-chain-key");
        o = o->next;
        r = r->next;
        count++;
    }
    expect_bool(count <= pair->n, true, phase, "linked-loop-free");
}

static void insert_linked_pair(struct linked_pair *pair, size_t idx, const char *phase)
{
    bool oret = linked_add_one(&oracle_impl, &pair->oroot, &pair->onodes[idx]);
    bool rret = linked_add_one(&rust_impl, &pair->rroot, &pair->rnodes[idx]);
    expect_bool(oret, rret, phase, "linked-insert-return");
    pair->active[idx] = true;
    compare_linked_pair(pair, phase);
}

static void erase_linked_pair(struct linked_pair *pair, size_t idx, const char *phase)
{
    bool oret = oracle_impl.erase_linked(&pair->onodes[idx].link, &pair->oroot);
    bool rret = rust_impl.erase_linked(&pair->rnodes[idx].link, &pair->rroot);
    expect_bool(oret, rret, phase, "linked-erase-return");
    pair->active[idx] = false;
    compare_linked_pair(pair, phase);
}

static int choose_linked_by_state(struct linked_pair *pair, bool active, uint32_t entropy)
{
    size_t count = 0;
    size_t want;
    size_t i;

    for (i = 0; i < pair->n; i++) {
        if (pair->active[i] == active)
            count++;
    }
    if (!count)
        return -1;
    want = entropy % count;
    for (i = 0; i < pair->n; i++) {
        if (pair->active[i] == active && !want--)
            return (int)i;
    }
    return -1;
}

static void linked_api_patterns(void)
{
    unsigned int seed;
    size_t i;

    for (seed = 0; seed < 4; seed++) {
        struct linked_pair pair;
        unsigned int step;
        reset_linked_pair(&pair, 128, seed == 0 ? UINT32_MAX : 31);
        rng_state = 0x3141592653589793ULL + seed * 0x2718281ULL;
        for (i = 0; i < pair.n; i += 2)
            insert_linked_pair(&pair, i, "linked-even-insert");
        for (i = 1; i < pair.n; i += 2)
            insert_linked_pair(&pair, i, "linked-odd-insert");
        for (step = 0; step < 500; step++) {
            if (rnd_below(100) < 44) {
                int idx = choose_linked_by_state(&pair, false, rnd_below(1000));
                if (idx >= 0)
                    insert_linked_pair(&pair, (size_t)idx, "linked-random-insert");
            } else {
                int idx = choose_linked_by_state(&pair, true, rnd_below(1000));
                if (idx >= 0)
                    erase_linked_pair(&pair, (size_t)idx, "linked-random-erase");
            }
        }
        for (;;) {
            int idx = choose_linked_by_state(&pair, true, rnd_below(1000));
            if (idx < 0)
                break;
            erase_linked_pair(&pair, (size_t)idx, "linked-drain");
        }
    }
}

static void edge_cases(void)
{
    struct rb_root empty = { NULL };
    struct test_node empty_node;
    memset(&empty_node, 0, sizeof(empty_node));
    empty_node.index = 0;
    empty_node.rb.__rb_parent_color = (unsigned long)&empty_node.rb;

    expect_u64(oracle_impl.first_postorder(&empty) == NULL,
               rust_impl.first_postorder(&empty) == NULL, "edge", "first-postorder-empty");
    expect_u64(oracle_impl.next_postorder(NULL) == NULL,
               rust_impl.next_postorder(NULL) == NULL, "edge", "next-postorder-null");
    expect_u64(oracle_impl.next(&empty_node.rb) == NULL,
               rust_impl.next(&empty_node.rb) == NULL, "edge", "next-empty-node");
    expect_u64(oracle_impl.prev(&empty_node.rb) == NULL,
               rust_impl.prev(&empty_node.rb) == NULL, "edge", "prev-empty-node");
}

int main(void)
{
    edge_cases();
    deterministic_plain_matrix();
    randomized_plain_interleavings();
    erase_during_iteration_patterns();
    deterministic_augmented_deep();
    randomized_augmented_interleavings();
    postorder_invalidation_pattern();
    linked_api_patterns();

    printf("rbtree differential: checks=%llu failures=%llu\n",
           (unsigned long long)checks, (unsigned long long)failures);
    return failures ? 1 : 0;
}
