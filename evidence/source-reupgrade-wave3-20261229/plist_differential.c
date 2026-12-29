// SPDX-License-Identifier: GPL-2.0-or-later
/* Host-only adversarial differential harness for lib/plist.  It executes the
 * renamed pristine C oracle object and the genuine Rust object on identical
 * plist inputs.  The harness provides the two DEBUG_LIST validation entry
 * points used by both objects, logs every validation call and its exact
 * new/prev/next or entry operand identities before performing upstream's
 * validation checks, and compares the resulting event streams.  It also
 * compares complete head/node/prio-list topology, signed priority ordering,
 * same-priority FIFO placement, requeue behavior, representative-list links,
 * deletion reinitialization state, and validation-driven mutation order.
 * Validation-only tooling; not part of the kernel build.
 */
#include <limits.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define CAP 241U
#define EVENT_CAP 8192U

struct list_head {
    struct list_head *next;
    struct list_head *prev;
};

struct plist_head {
    struct list_head node_list;
};

struct plist_node {
    int prio;
    struct list_head prio_list;
    struct list_head node_list;
};

extern void plist_add_oracle(struct plist_node *node, struct plist_head *head);
extern void plist_del_oracle(struct plist_node *node, struct plist_head *head);
extern void plist_requeue_oracle(struct plist_node *node, struct plist_head *head);

extern void plist_add(struct plist_node *node, struct plist_head *head);
extern void plist_del(struct plist_node *node, struct plist_head *head);
extern void plist_requeue(struct plist_node *node, struct plist_head *head);

struct test_plist_node {
    struct plist_node pn;
    int index;
    unsigned long long seq;
};

struct plist_pair {
    struct test_plist_node onodes[CAP];
    struct test_plist_node rnodes[CAP];
    struct plist_head ohead;
    struct plist_head rhead;
    bool active[CAP];
    size_t n;
};

enum list_member {
    MEM_HEAD_NODE = 0,
    MEM_PRIO = 1,
    MEM_NODE = 2,
    MEM_UNKNOWN = 3,
};

struct event {
    uint8_t kind;
    int aobj;
    int amem;
    int bobj;
    int bmem;
    int cobj;
    int cmem;
};

struct event_stream {
    struct event events[EVENT_CAP];
    size_t len;
};

static struct event_stream event_streams[2];
static unsigned int active_event_stream;
static struct test_plist_node *current_nodes;
static struct plist_head *current_head;
static size_t current_n;

static uint64_t checks;
static uint64_t failures;
static unsigned long long sequence_counter;

static void mismatch(const char *phase, const char *what)
{
    if (failures < 40)
        fprintf(stderr, "plist mismatch: phase=%s what=%s\n", phase, what);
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

static void init_list_head_host(struct list_head *list)
{
    list->next = list;
    list->prev = list;
}

static int node_index_from_node_link(struct list_head *link, struct plist_head *head)
{
    struct plist_node *pn;
    if (!link)
        return -3;
    if (link == &head->node_list)
        return -2;
    pn = (struct plist_node *)((char *)link - offsetof(struct plist_node, node_list));
    return ((struct test_plist_node *)pn)->index;
}

static int node_index_from_prio_link(struct list_head *link)
{
    struct plist_node *pn;
    if (!link)
        return -3;
    pn = (struct plist_node *)((char *)link - offsetof(struct plist_node, prio_list));
    return ((struct test_plist_node *)pn)->index;
}

static void encode_list_operand(struct list_head *link, int *obj, int *mem)
{
    size_t i;

    if (link == &current_head->node_list) {
        *obj = -1;
        *mem = MEM_HEAD_NODE;
        return;
    }
    for (i = 0; i < current_n; i++) {
        if (link == &current_nodes[i].pn.prio_list) {
            *obj = (int)i;
            *mem = MEM_PRIO;
            return;
        }
        if (link == &current_nodes[i].pn.node_list) {
            *obj = (int)i;
            *mem = MEM_NODE;
            return;
        }
    }
    *obj = -2;
    *mem = MEM_UNKNOWN;
}

static void event_reset(unsigned int stream)
{
    event_streams[stream].len = 0;
}

static void event_log(uint8_t kind, struct list_head *a, struct list_head *b,
                      struct list_head *c)
{
    struct event_stream *stream = &event_streams[active_event_stream];
    struct event *e;

    if (stream->len >= EVENT_CAP)
        return;
    e = &stream->events[stream->len++];
    e->kind = kind;
    encode_list_operand(a, &e->aobj, &e->amem);
    if (b)
        encode_list_operand(b, &e->bobj, &e->bmem);
    else {
        e->bobj = -4;
        e->bmem = MEM_UNKNOWN;
    }
    if (c)
        encode_list_operand(c, &e->cobj, &e->cmem);
    else {
        e->cobj = -4;
        e->cmem = MEM_UNKNOWN;
    }
}

static void compare_event_streams(const char *phase)
{
    size_t i, n;
    expect_u64(event_streams[0].len, event_streams[1].len, phase, "validation-event-count");
    n = event_streams[0].len;
    if (n > event_streams[1].len)
        n = event_streams[1].len;
    for (i = 0; i < n; i++) {
        struct event *o = &event_streams[0].events[i];
        struct event *r = &event_streams[1].events[i];
        expect_u64(o->kind, r->kind, phase, "validation-event-kind");
        expect_u64((uint64_t)o->aobj, (uint64_t)r->aobj, phase, "validation-event-a-object");
        expect_u64((uint64_t)o->amem, (uint64_t)r->amem, phase, "validation-event-a-member");
        expect_u64((uint64_t)o->bobj, (uint64_t)r->bobj, phase, "validation-event-b-object");
        expect_u64((uint64_t)o->bmem, (uint64_t)r->bmem, phase, "validation-event-b-member");
        expect_u64((uint64_t)o->cobj, (uint64_t)r->cobj, phase, "validation-event-c-object");
        expect_u64((uint64_t)o->cmem, (uint64_t)r->cmem, phase, "validation-event-c-member");
    }
}

/* DEBUG_LIST validation provider shared by both objects.  The checks are the
 * upstream list_debug.c structural checks for the valid, poison-free states
 * exercised here; the operand event is logged before validation, preserving
 * the exact externally visible validation-call boundary.
 */
bool __list_add_valid_or_report(struct list_head *new, struct list_head *prev,
                                struct list_head *next)
{
    bool valid = true;
    event_log('A', new, prev, next);
    if (!prev || !next)
        valid = false;
    else if (next->prev != prev || prev->next != next || new == prev || new == next)
        valid = false;
    return valid;
}

bool __list_del_entry_valid_or_report(struct list_head *entry)
{
    struct list_head *prev, *next;
    bool valid = true;

    event_log('D', entry, NULL, NULL);
    prev = entry->prev;
    next = entry->next;
    if (!prev || !next)
        valid = false;
    else if (prev->next != entry || next->prev != entry)
        valid = false;
    return valid;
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

static void reset_pair(struct plist_pair *pair, size_t n)
{
    size_t i;
    memset(pair, 0, sizeof(*pair));
    pair->n = n;
    init_list_head_host(&pair->ohead.node_list);
    init_list_head_host(&pair->rhead.node_list);
    for (i = 0; i < n; i++) {
        pair->onodes[i].index = (int)i;
        pair->rnodes[i].index = (int)i;
        pair->onodes[i].pn.prio = 0;
        pair->rnodes[i].pn.prio = 0;
        init_list_head_host(&pair->onodes[i].pn.prio_list);
        init_list_head_host(&pair->onodes[i].pn.node_list);
        init_list_head_host(&pair->rnodes[i].pn.prio_list);
        init_list_head_host(&pair->rnodes[i].pn.node_list);
    }
}

static void validate_serialized_one(struct test_plist_node *nodes,
                                    struct plist_head *head,
                                    const bool active[CAP], size_t n,
                                    const char *phase, const char *implname)
{
    struct list_head *link = head->node_list.next;
    struct plist_node *last_node = NULL;
    size_t count = 0, active_count = 0, i;
    bool have_prev = false;
    int prev_prio = 0;
    unsigned long long prev_seq = 0;

    for (i = 0; i < n; i++) {
        if (active[i])
            active_count++;
    }

    while (link != &head->node_list && count <= n) {
        int idx = node_index_from_node_link(link, head);
        struct test_plist_node *tn;
        checks++;
        if (idx < 0 || idx >= (int)n || !active[idx]) {
            mismatch(phase, implname);
            break;
        }
        tn = &nodes[idx];
        if (have_prev) {
            checks++;
            if (tn->pn.prio < prev_prio)
                mismatch(phase, implname);
            checks++;
            if (tn->pn.prio == prev_prio && tn->seq < prev_seq)
                mismatch(phase, implname);
        }
        prev_prio = tn->pn.prio;
        prev_seq = tn->seq;
        have_prev = true;
        last_node = &tn->pn;
        link = tn->pn.node_list.next;
        count++;
    }

    expect_u64(count, active_count, phase, implname);
    expect_bool(link == &head->node_list, true, phase, implname);
    if (count) {
        checks++;
        if (!last_node || head->node_list.prev != &last_node->node_list)
            mismatch(phase, implname);
    } else {
        expect_bool(head->node_list.prev == &head->node_list, true, phase, implname);
    }
}

static void compare_node_fields(struct plist_pair *pair, const char *phase)
{
    size_t i;

    expect_u64((uint64_t)node_index_from_node_link(pair->ohead.node_list.next, &pair->ohead),
               (uint64_t)node_index_from_node_link(pair->rhead.node_list.next, &pair->rhead),
               phase, "head-next-index");
    expect_u64((uint64_t)node_index_from_node_link(pair->ohead.node_list.prev, &pair->ohead),
               (uint64_t)node_index_from_node_link(pair->rhead.node_list.prev, &pair->rhead),
               phase, "head-prev-index");

    for (i = 0; i < pair->n; i++) {
        struct test_plist_node *o = &pair->onodes[i];
        struct test_plist_node *r = &pair->rnodes[i];
        expect_u64((uint64_t)(uint32_t)o->pn.prio, (uint64_t)(uint32_t)r->pn.prio,
                   phase, "prio");
        expect_u64(o->seq, r->seq, phase, "sequence");
        expect_u64((uint64_t)node_index_from_prio_link(o->pn.prio_list.next),
                   (uint64_t)node_index_from_prio_link(r->pn.prio_list.next),
                   phase, "prio-next-index");
        expect_u64((uint64_t)node_index_from_prio_link(o->pn.prio_list.prev),
                   (uint64_t)node_index_from_prio_link(r->pn.prio_list.prev),
                   phase, "prio-prev-index");
        expect_u64((uint64_t)node_index_from_node_link(o->pn.node_list.next, &pair->ohead),
                   (uint64_t)node_index_from_node_link(r->pn.node_list.next, &pair->rhead),
                   phase, "node-next-index");
        expect_u64((uint64_t)node_index_from_node_link(o->pn.node_list.prev, &pair->ohead),
                   (uint64_t)node_index_from_node_link(r->pn.node_list.prev, &pair->rhead),
                   phase, "node-prev-index");
    }
}

static void compare_full(struct plist_pair *pair, const char *phase)
{
    compare_node_fields(pair, phase);
    validate_serialized_one(pair->onodes, &pair->ohead, pair->active, pair->n,
                            phase, "oracle-serial-order");
    validate_serialized_one(pair->rnodes, &pair->rhead, pair->active, pair->n,
                            phase, "rust-serial-order");
}

static void prepare_operation(struct plist_pair *pair, unsigned int stream)
{
    active_event_stream = stream;
    event_reset(stream);
    if (stream == 0) {
        current_nodes = pair->onodes;
        current_head = &pair->ohead;
    } else {
        current_nodes = pair->rnodes;
        current_head = &pair->rhead;
    }
    current_n = pair->n;
}

static void add_pair(struct plist_pair *pair, size_t idx, int prio, const char *phase)
{
    pair->onodes[idx].pn.prio = prio;
    pair->rnodes[idx].pn.prio = prio;
    pair->onodes[idx].seq = ++sequence_counter;
    pair->rnodes[idx].seq = sequence_counter;

    prepare_operation(pair, 0);
    plist_add_oracle(&pair->onodes[idx].pn, &pair->ohead);
    prepare_operation(pair, 1);
    plist_add(&pair->rnodes[idx].pn, &pair->rhead);
    pair->active[idx] = true;
    compare_event_streams(phase);
    compare_full(pair, phase);
}

static void del_pair(struct plist_pair *pair, size_t idx, const char *phase)
{
    prepare_operation(pair, 0);
    plist_del_oracle(&pair->onodes[idx].pn, &pair->ohead);
    prepare_operation(pair, 1);
    plist_del(&pair->rnodes[idx].pn, &pair->rhead);
    pair->active[idx] = false;
    compare_event_streams(phase);
    compare_full(pair, phase);
}

static bool requeue_would_move(struct plist_pair *pair, size_t idx)
{
    struct test_plist_node *node = &pair->onodes[idx];
    int next_idx;
    if (pair->ohead.node_list.prev == &node->pn.node_list)
        return false;
    next_idx = node_index_from_node_link(node->pn.node_list.next, &pair->ohead);
    if (next_idx < 0 || next_idx >= (int)pair->n)
        return false;
    return pair->onodes[next_idx].pn.prio == node->pn.prio;
}

static void requeue_pair(struct plist_pair *pair, size_t idx, const char *phase)
{
    bool would_move = requeue_would_move(pair, idx);
    if (would_move) {
        pair->onodes[idx].seq = ++sequence_counter;
        pair->rnodes[idx].seq = sequence_counter;
    }

    prepare_operation(pair, 0);
    plist_requeue_oracle(&pair->onodes[idx].pn, &pair->ohead);
    prepare_operation(pair, 1);
    plist_requeue(&pair->rnodes[idx].pn, &pair->rhead);
    compare_event_streams(phase);
    compare_full(pair, phase);
}

static void validation_failure_insertion_topology(void)
{
    struct plist_pair p;
    struct test_plist_node *o3, *r3, *o1, *r1;

    /* Build a valid three-priority list, then corrupt only the serialized
     * forward link that the final insertion validator must inspect.  The
     * priority-representative ring remains valid, so upstream first performs
     * the new priority's prio_list insertion and then suppresses only the
     * corrupted serialized node_list insertion.  This partial-mutation shape
     * is intentional upstream DEBUG_LIST behavior.
     */
    reset_pair(&p, 4);
    add_pair(&p, 0, 0, "validation-insert-build-a");
    add_pair(&p, 1, 2, "validation-insert-build-b");
    add_pair(&p, 2, 4, "validation-insert-build-c");

    p.onodes[1].pn.node_list.next = &p.onodes[1].pn.node_list;
    p.rnodes[1].pn.node_list.next = &p.rnodes[1].pn.node_list;

    p.onodes[3].pn.prio = 3;
    p.rnodes[3].pn.prio = 3;
    p.onodes[3].seq = ++sequence_counter;
    p.rnodes[3].seq = sequence_counter;
    prepare_operation(&p, 0);
    plist_add_oracle(&p.onodes[3].pn, &p.ohead);
    prepare_operation(&p, 1);
    plist_add(&p.rnodes[3].pn, &p.rhead);
    compare_event_streams("validation-failure-insertion");
    compare_node_fields(&p, "validation-failure-insertion");

    expect_u64(event_streams[0].len, 2, "validation-failure-insertion",
               "oracle-two-add-validations");
    expect_u64(event_streams[1].len, 2, "validation-failure-insertion",
               "rust-two-add-validations");

    o3 = &p.onodes[3];
    r3 = &p.rnodes[3];
    o1 = &p.onodes[1];
    r1 = &p.rnodes[1];

    /* The representative insertion is before the corrupted serialized-list
     * operation and therefore does happen in both implementations. */
    expect_bool(o3->pn.prio_list.next != &o3->pn.prio_list, true,
                "validation-failure-insertion", "oracle-prio-partially-linked-next");
    expect_bool(o3->pn.prio_list.prev != &o3->pn.prio_list, true,
                "validation-failure-insertion", "oracle-prio-partially-linked-prev");
    expect_bool(r3->pn.prio_list.next != &r3->pn.prio_list, true,
                "validation-failure-insertion", "rust-prio-partially-linked-next");
    expect_bool(r3->pn.prio_list.prev != &r3->pn.prio_list, true,
                "validation-failure-insertion", "rust-prio-partially-linked-prev");

    /* The failed serialized insertion performs none of the four structural
     * stores; node 3's node_list remains exactly the initialized self-ring. */
    expect_bool(o3->pn.node_list.next == &o3->pn.node_list, true,
                "validation-failure-insertion", "oracle-node-insert-suppressed-next");
    expect_bool(o3->pn.node_list.prev == &o3->pn.node_list, true,
                "validation-failure-insertion", "oracle-node-insert-suppressed-prev");
    expect_bool(r3->pn.node_list.next == &r3->pn.node_list, true,
                "validation-failure-insertion", "rust-node-insert-suppressed-next");
    expect_bool(r3->pn.node_list.prev == &r3->pn.node_list, true,
                "validation-failure-insertion", "rust-node-insert-suppressed-prev");

    /* The injected neighbor corruption itself is not repaired. */
    expect_bool(o1->pn.node_list.next == &o1->pn.node_list, true,
                "validation-failure-insertion", "oracle-corruption-preserved");
    expect_bool(r1->pn.node_list.next == &r1->pn.node_list, true,
                "validation-failure-insertion", "rust-corruption-preserved");
}

static void validation_failure_delete_topology(void)
{
    struct plist_pair p;
    struct test_plist_node *o1, *r1;

    /* Node 1 is a same-priority non-representative, so plist_del reaches only
     * the serialized node_list deletion.  Corrupt that entry's next pointer
     * into a self-link.  The validator must suppress unlinking, but upstream
     * list_del_init must still reinitialize the entry afterwards.
     */
    reset_pair(&p, 3);
    add_pair(&p, 0, 0, "validation-delete-build-a");
    add_pair(&p, 1, 0, "validation-delete-build-b");
    add_pair(&p, 2, 1, "validation-delete-build-c");

    p.onodes[1].pn.node_list.next = &p.onodes[1].pn.node_list;
    p.rnodes[1].pn.node_list.next = &p.rnodes[1].pn.node_list;

    prepare_operation(&p, 0);
    plist_del_oracle(&p.onodes[1].pn, &p.ohead);
    prepare_operation(&p, 1);
    plist_del(&p.rnodes[1].pn, &p.rhead);
    compare_event_streams("validation-failure-delete");
    compare_node_fields(&p, "validation-failure-delete");

    expect_u64(event_streams[0].len, 1, "validation-failure-delete",
               "oracle-one-delete-validation");
    expect_u64(event_streams[1].len, 1, "validation-failure-delete",
               "rust-one-delete-validation");

    o1 = &p.onodes[1];
    r1 = &p.rnodes[1];
    expect_bool(o1->pn.node_list.next == &o1->pn.node_list, true,
                "validation-failure-delete", "oracle-unconditional-init-next");
    expect_bool(o1->pn.node_list.prev == &o1->pn.node_list, true,
                "validation-failure-delete", "oracle-unconditional-init-prev");
    expect_bool(r1->pn.node_list.next == &r1->pn.node_list, true,
                "validation-failure-delete", "rust-unconditional-init-next");
    expect_bool(r1->pn.node_list.prev == &r1->pn.node_list, true,
                "validation-failure-delete", "rust-unconditional-init-prev");

    /* Neighbor links remain unmodified: failed validation suppressed the
     * unlink rather than partially deleting through corrupted links. */
    expect_bool(p.onodes[0].pn.node_list.next == &p.onodes[1].pn.node_list, true,
                "validation-failure-delete", "oracle-prev-neighbor-preserved");
    expect_bool(p.rnodes[0].pn.node_list.next == &p.rnodes[1].pn.node_list, true,
                "validation-failure-delete", "rust-prev-neighbor-preserved");
    expect_bool(p.onodes[2].pn.node_list.prev == &p.onodes[1].pn.node_list, true,
                "validation-failure-delete", "oracle-next-neighbor-preserved");
    expect_bool(p.rnodes[2].pn.node_list.prev == &p.rnodes[1].pn.node_list, true,
                "validation-failure-delete", "rust-next-neighbor-preserved");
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
        for (i = 0; i < n; i++)
            order[i] = (i + n / 3) % n;
    }
}

static int priority_for_mode(size_t i, int mode)
{
    static const int edge[] = {
        INT_MIN, INT_MIN + 1, -1000, -2, -1, 0, 1, 2, 999, INT_MAX - 1, INT_MAX,
    };
    uint64_t z;

    switch (mode) {
    case 0:
        return (int)i - 40;
    case 1:
        return 220 - (int)i;
    case 2:
        return (int)(i % 5) - 2;
    case 3:
        return 7;
    case 4:
        return edge[i % (sizeof(edge) / sizeof(edge[0]))];
    case 5:
        /* Alternating low/high blocks create frequent bidirectional-search
         * crossings without being a simple sorted order.
         */
        return (i % 2) ? 100 - (int)(i % 23) : -100 + (int)(i % 19);
    default:
        z = (i + 1) * 0x9e3779b97f4a7c15ULL;
        z ^= z >> 29;
        z *= 0xbf58476d1ce4e5b9ULL;
        return (int)(z % 23) - 11;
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
            struct plist_pair p;
            n = 61 + (size_t)(mode * 17 + kind * 3);
            if (n > CAP)
                n = CAP;
            reset_pair(&p, n);
            permutation(order, n, kind);

            for (i = 0; i < n; i++) {
                size_t idx = order[i];
                add_pair(&p, idx, priority_for_mode(idx, mode), "deterministic-add");
            }

            /* Exercise requeue across representatives, non-representatives,
             * priority boundaries, no-op cases, and tail groups.
             */
            for (i = 0; i < n; i += 2) {
                size_t idx = order[i];
                requeue_pair(&p, idx, "deterministic-requeue-full");
            }

            for (i = 0; i < n; i += 3)
                del_pair(&p, order[i], "deterministic-delete");
            for (i = 1; i < n; i += 4) {
                if (p.active[order[i]])
                    requeue_pair(&p, order[i], "deterministic-requeue-partial");
            }
            for (i = 0; i < n; i += 3) {
                int prio = priority_for_mode(order[i], mode) + ((mode + kind) % 3) - 1;
                add_pair(&p, order[i], prio, "deterministic-reinsert");
            }
            for (i = n; i > 0; i--) {
                if (p.active[order[i - 1]])
                    del_pair(&p, order[i - 1], "deterministic-drain");
            }
        }
    }
}

static int random_priority(void)
{
    uint64_t z = rnd64();
    switch (z % 16) {
    case 0: return INT_MIN;
    case 1: return INT_MIN + 1;
    case 2: return INT_MAX - 1;
    case 3: return INT_MAX;
    case 4: return -1;
    case 5: return 0;
    case 6: return 1;
    default: return (int)((z >> 8) % 9) - 4;
    }
}

static void randomized_interleavings(void)
{
    struct plist_pair p;
    size_t active_count = 0;
    unsigned int step;

    rng_state = 0x452821e638d01377ULL;
    reset_pair(&p, CAP);
    for (step = 0; step < 2400; step++) {
        size_t idx = rnd_below(CAP);
        uint64_t z = rnd64();
        unsigned int op = (unsigned int)(z % 10);

        if (!p.active[idx] && (op < 4 || active_count < CAP / 4)) {
            add_pair(&p, idx, random_priority(), "random-add");
            active_count++;
        } else if (p.active[idx] && op < 7) {
            del_pair(&p, idx, "random-delete");
            active_count--;
        } else if (p.active[idx]) {
            requeue_pair(&p, idx, "random-requeue");
        }
    }

    while (active_count) {
        size_t idx = rnd_below(CAP);
        if (!p.active[idx])
            continue;
        del_pair(&p, idx, "random-drain");
        active_count--;
    }
}

static void focused_requeue_topology(void)
{
    static const int priorities[] = {
        0, 0, 0, 1, 1, 2, 2, 2, 3, 4, 4, 4,
    };
    struct plist_pair p;
    size_t i, n = sizeof(priorities) / sizeof(priorities[0]);

    reset_pair(&p, n);
    for (i = 0; i < n; i++)
        add_pair(&p, i, priorities[i], "focused-requeue-build");

    /* Last overall node: upstream early return without an event. */
    requeue_pair(&p, 11, "focused-requeue-last-noop");
    /* Next priority differs: upstream early return without an event. */
    requeue_pair(&p, 8, "focused-requeue-boundary-noop");
    /* Non-representative in a same-priority chain: exercises the serialized
     * scan path because the replacement node has an empty prio_list.
     */
    requeue_pair(&p, 1, "focused-requeue-nonrepresentative-scan");
    /* Representative in an interior priority group: plist_del installs the
     * next same-priority node into prio_list, then the representative-ring
     * shortcut selects the following priority's first serialized node.
     */
    requeue_pair(&p, 0, "focused-requeue-interior-representative");
    /* First node of the final priority group: after replacement, the
     * representative ring wraps to the first priority and upstream queues at
     * the plist head.
     */
    requeue_pair(&p, 9, "focused-requeue-final-wrap");
    /* Boundary cases after those mutations. */
    requeue_pair(&p, 10, "focused-requeue-after-wrap-a");
    requeue_pair(&p, 6, "focused-requeue-after-wrap-b");

    while (p.ohead.node_list.next != &p.ohead.node_list) {
        int idx = node_index_from_node_link(p.ohead.node_list.next, &p.ohead);
        if (idx < 0)
            break;
        del_pair(&p, (size_t)idx, "focused-requeue-drain");
    }
}

int main(void)
{
    focused_requeue_topology();
    validation_failure_insertion_topology();
    validation_failure_delete_topology();
    deterministic_matrix();
    randomized_interleavings();

    printf("plist differential: checks=%llu failures=%llu\n",
           (unsigned long long)checks, (unsigned long long)failures);
    return failures ? 1 : 0;
}
