// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential and concurrency harness for lib/llist.  Sequential
 * tests compare exact return identities and complete link/head state between
 * the renamed oracle object and the genuine Rust object.  Concurrency tests
 * cannot meaningfully compare timing-dependent interleavings; instead they run
 * the same producer/single-consumer shape against both implementations and
 * verify the upstream ownership multiset exactly.  Not part of the kernel build.
 */
#include <pthread.h>
#include <sched.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct llist_node {
    struct llist_node *next;
};

struct llist_head {
    struct llist_node *first;
};

typedef struct llist_node *(*del_first_fn)(struct llist_head *head);
typedef bool (*del_first_this_fn)(struct llist_head *head, struct llist_node *this);
typedef struct llist_node *(*reverse_fn)(struct llist_node *head);

extern struct llist_node *llist_del_first_oracle(struct llist_head *head);
extern bool llist_del_first_this_oracle(struct llist_head *head, struct llist_node *this);
extern struct llist_node *llist_reverse_order_oracle(struct llist_node *head);

extern struct llist_node *llist_del_first(struct llist_head *head);
extern bool llist_del_first_this(struct llist_head *head, struct llist_node *this);
extern struct llist_node *llist_reverse_order(struct llist_node *head);

struct implementation {
    const char *name;
    del_first_fn del_first;
    del_first_this_fn del_first_this;
    reverse_fn reverse_order;
};

static const struct implementation implementations[] = {
    { "oracle", llist_del_first_oracle, llist_del_first_this_oracle,
      llist_reverse_order_oracle },
    { "rust", llist_del_first, llist_del_first_this, llist_reverse_order },
};

static uint64_t checks;
static uint64_t failures;

static void note_failure(const char *what, const char *implementation)
{
    if (failures < 20)
        fprintf(stderr, "llist mismatch: %s implementation=%s\n", what, implementation);
    failures++;
}

static int node_index(struct llist_node *base, size_t len, struct llist_node *node)
{
    ptrdiff_t index;

    if (!node)
        return -1;
    if (node < base || node >= base + len)
        return -2;
    index = node - base;
    if (base + index != node)
        return -2;
    return (int)index;
}

static void check_state(struct llist_head *oracle_head, struct llist_node *oracle_nodes,
                        struct llist_head *rust_head, struct llist_node *rust_nodes,
                        size_t len, const char *phase)
{
    int oracle_first = node_index(oracle_nodes, len, oracle_head->first);
    int rust_first = node_index(rust_nodes, len, rust_head->first);
    size_t i;

    checks++;
    if (oracle_first != rust_first) {
        note_failure(phase, "head-index");
        return;
    }
    for (i = 0; i < len; i++) {
        int oracle_next = node_index(oracle_nodes, len, oracle_nodes[i].next);
        int rust_next = node_index(rust_nodes, len, rust_nodes[i].next);
        checks++;
        if (oracle_next != rust_next) {
            note_failure(phase, "next-index");
            return;
        }
    }
}

static void build_chain(struct llist_head *head, struct llist_node *nodes, size_t len)
{
    size_t i;

    head->first = len ? &nodes[0] : NULL;
    for (i = 0; i < len; i++)
        nodes[i].next = i + 1 < len ? &nodes[i + 1] : NULL;
}

static void sequential_reverse(size_t len)
{
    struct llist_node *oracle_nodes = calloc(len ? len : 1, sizeof(*oracle_nodes));
    struct llist_node *rust_nodes = calloc(len ? len : 1, sizeof(*rust_nodes));
    struct llist_head oracle_head;
    struct llist_head rust_head;
    struct llist_node *oracle_result;
    struct llist_node *rust_result;
    int oracle_index;
    int rust_index;
    size_t i;

    if (!oracle_nodes || !rust_nodes) {
        fprintf(stderr, "allocation failure\n");
        exit(2);
    }

    build_chain(&oracle_head, oracle_nodes, len);
    build_chain(&rust_head, rust_nodes, len);
    oracle_result = implementations[0].reverse_order(oracle_head.first);
    rust_result = implementations[1].reverse_order(rust_head.first);
    oracle_index = node_index(oracle_nodes, len, oracle_result);
    rust_index = node_index(rust_nodes, len, rust_result);
    checks++;
    if (oracle_index != rust_index)
        note_failure("reverse return identity", "sequential");

    /* Reversing a forward chain must produce exactly reverse index order. */
    for (i = 0; i < len; i++) {
        size_t expect = len - i - 1;
        checks++;
        if (!oracle_result || (size_t)node_index(oracle_nodes, len, oracle_result) != expect)
            note_failure("oracle reverse order", "sequential");
        checks++;
        if (!rust_result || (size_t)node_index(rust_nodes, len, rust_result) != expect)
            note_failure("rust reverse order", "sequential");
        if (oracle_result)
            oracle_result = oracle_result->next;
        if (rust_result)
            rust_result = rust_result->next;
    }
    checks++;
    if (oracle_result != NULL || rust_result != NULL)
        note_failure("reverse termination", "sequential");

    /* Compare implementation states after normalization back to indexed form. */
    oracle_head.first = len ? &oracle_nodes[len - 1] : NULL;
    rust_head.first = len ? &rust_nodes[len - 1] : NULL;
    check_state(&oracle_head, oracle_nodes, &rust_head, rust_nodes, len,
                "reverse final state");

    free(oracle_nodes);
    free(rust_nodes);
}

static void sequential_del_first(size_t len)
{
    struct llist_node *oracle_nodes = calloc(len ? len : 1, sizeof(*oracle_nodes));
    struct llist_node *rust_nodes = calloc(len ? len : 1, sizeof(*rust_nodes));
    struct llist_head oracle_head;
    struct llist_head rust_head;
    size_t step;

    if (!oracle_nodes || !rust_nodes) {
        fprintf(stderr, "allocation failure\n");
        exit(2);
    }

    build_chain(&oracle_head, oracle_nodes, len);
    build_chain(&rust_head, rust_nodes, len);
    for (step = 0; step <= len; step++) {
        struct llist_node *oracle_result = implementations[0].del_first(&oracle_head);
        struct llist_node *rust_result = implementations[1].del_first(&rust_head);
        int oracle_index = node_index(oracle_nodes, len, oracle_result);
        int rust_index = node_index(rust_nodes, len, rust_result);

        checks++;
        if (oracle_index != rust_index)
            note_failure("del_first return identity", "sequential");
        if (step < len) {
            checks++;
            if (oracle_index != (int)step || rust_index != (int)step)
                note_failure("del_first expected identity", "sequential");
        } else {
            checks++;
            if (oracle_index != -1 || rust_index != -1)
                note_failure("del_first empty result", "sequential");
        }
        check_state(&oracle_head, oracle_nodes, &rust_head, rust_nodes, len,
                    "del_first state");
    }

    free(oracle_nodes);
    free(rust_nodes);
}

static void sequential_del_first_this(size_t len, size_t target)
{
    struct llist_node *oracle_nodes = calloc(len ? len : 1, sizeof(*oracle_nodes));
    struct llist_node *rust_nodes = calloc(len ? len : 1, sizeof(*rust_nodes));
    struct llist_head oracle_head;
    struct llist_head rust_head;
    bool oracle_result;
    bool rust_result;

    if (!oracle_nodes || !rust_nodes) {
        fprintf(stderr, "allocation failure\n");
        exit(2);
    }

    build_chain(&oracle_head, oracle_nodes, len);
    build_chain(&rust_head, rust_nodes, len);
    oracle_result = implementations[0].del_first_this(&oracle_head, &oracle_nodes[target]);
    rust_result = implementations[1].del_first_this(&rust_head, &rust_nodes[target]);
    checks++;
    if (oracle_result != rust_result)
        note_failure("del_first_this boolean", "sequential");
    checks++;
    if (oracle_result != (target == 0) || rust_result != (target == 0))
        note_failure("del_first_this expected boolean", "sequential");
    check_state(&oracle_head, oracle_nodes, &rust_head, rust_nodes, len,
                "del_first_this state");

    free(oracle_nodes);
    free(rust_nodes);
}

/* Validation-harness implementation of upstream inline llist_add().  The
 * production inline helper is not part of lib/llist.c; this is merely the
 * producer side needed to exercise the out-of-line consumer under contention.
 * The builtin compare-exchange is a LOCKed full-order operation on x86-64,
 * matching upstream's non-suffixed try_cmpxchg composition.
 */
static bool harness_llist_add(struct llist_node *new_node, struct llist_head *head)
{
    struct llist_node *first = __atomic_load_n(&head->first, __ATOMIC_RELAXED);

    do {
        new_node->next = first;
    } while (!__atomic_compare_exchange_n(&head->first, &first, new_node, true,
                                          __ATOMIC_SEQ_CST, __ATOMIC_RELAXED));

    return first == NULL;
}

#define PRODUCERS 4
#define PER_PRODUCER 160
#define CONCURRENT_NODES (PRODUCERS * PER_PRODUCER)
#define CONCURRENT_ROUNDS 36

struct producer_args {
    struct llist_head *head;
    struct llist_node *nodes;
    volatile uint32_t *start;
    volatile uint32_t *done;
};

static void *producer_main(void *arg)
{
    struct producer_args *args = arg;
    unsigned int i;

    while (!__atomic_load_n(args->start, __ATOMIC_ACQUIRE))
        sched_yield();
    for (i = 0; i < PER_PRODUCER; i++)
        harness_llist_add(&args->nodes[i], args->head);
    __atomic_add_fetch(args->done, 1, __ATOMIC_RELEASE);
    return NULL;
}

static void concurrent_consumer_shape(const struct implementation *implementation)
{
    size_t round;

    for (round = 0; round < CONCURRENT_ROUNDS; round++) {
        struct llist_head head = { NULL };
        struct llist_node nodes[CONCURRENT_NODES];
        struct producer_args args[PRODUCERS];
        pthread_t threads[PRODUCERS];
        unsigned char seen[CONCURRENT_NODES];
        volatile uint32_t start = 0;
        volatile uint32_t done = 0;
        size_t consumed = 0;
        unsigned int producer;

        memset(nodes, 0, sizeof(nodes));
        memset(seen, 0, sizeof(seen));
        for (producer = 0; producer < PRODUCERS; producer++) {
            args[producer].head = &head;
            args[producer].nodes = nodes + producer * PER_PRODUCER;
            args[producer].start = &start;
            args[producer].done = &done;
            if (pthread_create(&threads[producer], NULL, producer_main,
                               &args[producer]) != 0) {
                fprintf(stderr, "pthread_create failure\n");
                exit(2);
            }
        }

        __atomic_store_n(&start, 1, __ATOMIC_RELEASE);
        while (consumed < CONCURRENT_NODES) {
            struct llist_node *node = implementation->del_first(&head);
            ptrdiff_t index;

            if (!node) {
                if (__atomic_load_n(&done, __ATOMIC_ACQUIRE) == PRODUCERS) {
                    note_failure("concurrent producers finished with missing nodes",
                                 implementation->name);
                    break;
                }
                sched_yield();
                continue;
            }
            if (node < nodes || node >= nodes + CONCURRENT_NODES) {
                note_failure("concurrent consumed node outside population", implementation->name);
                break;
            }
            index = node - nodes;
            checks++;
            seen[index]++;
            if (seen[index] != 1)
                note_failure("concurrent consumed node multiplicity", implementation->name);
            consumed++;
        }

        for (producer = 0; producer < PRODUCERS; producer++) {
            if (pthread_join(threads[producer], NULL) != 0) {
                fprintf(stderr, "pthread_join failure\n");
                exit(2);
            }
        }

        checks++;
        if (head.first != NULL)
            note_failure("concurrent final head nonempty", implementation->name);
        for (size_t i = 0; i < CONCURRENT_NODES; i++) {
            checks++;
            if (seen[i] != 1)
                note_failure("concurrent ownership multiset", implementation->name);
        }
    }
}

int main(void)
{
    size_t len;
    size_t target;
    unsigned int implementation;

    for (len = 0; len <= 192; len++)
        sequential_reverse(len);

    for (len = 0; len <= 192; len++)
        sequential_del_first(len);

    for (len = 1; len <= 96; len++) {
        for (target = 0; target < len; target++)
            sequential_del_first_this(len, target);
    }

    for (implementation = 0;
         implementation < sizeof(implementations) / sizeof(implementations[0]);
         implementation++)
        concurrent_consumer_shape(&implementations[implementation]);

    printf("llist differential/concurrency: checks=%llu failures=%llu\n",
           (unsigned long long)checks, (unsigned long long)failures);
    return failures ? EXIT_FAILURE : EXIT_SUCCESS;
}
