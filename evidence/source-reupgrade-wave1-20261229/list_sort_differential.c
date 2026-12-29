// SPDX-License-Identifier: GPL-2.0
/* Host-only differential harness for lib/list_sort.  Links the renamed pristine
 * oracle object and the genuine Rust object together and compares exact output
 * order, circular forward/backward link structure, private-data propagation,
 * and the complete comparator event stream across deterministic input classes.
 * Not part of the kernel build.
 */
#include <limits.h>
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct list_head {
    struct list_head *next;
    struct list_head *prev;
};

typedef int (*list_cmp_func_t)(void *priv, const struct list_head *a,
                               const struct list_head *b);

extern void list_sort_oracle(void *priv, struct list_head *head, list_cmp_func_t cmp);
extern void list_sort(void *priv, struct list_head *head, list_cmp_func_t cmp);

struct test_node {
    int value;
    int serial;
    int index;
    int pad;
    struct list_head link;
};

struct cmp_event {
    int a_index;
    int b_index;
    int a_value;
    int b_value;
    int result;
};

#define MAX_EVENTS 70000
#define MAX_NODES 2048
#define CTX_MAGIC 0x115750a7u

struct cmp_ctx {
    uint32_t magic;
    int mode;
    size_t count;
    unsigned int priv_errors;
    struct cmp_event events[MAX_EVENTS];
};

static uint64_t checks;
static uint64_t failures;

static void note_failure(const char *what, size_t len, int pattern, int mode)
{
    if (failures < 20)
        fprintf(stderr, "list_sort mismatch: %s len=%zu pattern=%d mode=%d\n",
                what, len, pattern, mode);
    failures++;
}

static int compare_nodes(void *priv, const struct list_head *a, const struct list_head *b)
{
    struct cmp_ctx *ctx = priv;
    /* The node base is supplied through the test's container layout; the
     * implementation-independent index/value fields are what the differential
     * trace compares.  `nodes` is not needed because list links are embedded
     * at a fixed offset in every test node.
     */
    struct test_node *na = (struct test_node *)((const char *)a - offsetof(struct test_node, link));
    struct test_node *nb = (struct test_node *)((const char *)b - offsetof(struct test_node, link));
    int result;

    if (!ctx || ctx->magic != CTX_MAGIC) {
        return INT_MIN;
    }

    if (na->value > nb->value)
        result = 1;
    else if (na->value < nb->value)
        result = -1;
    else
        result = 0;

    switch (ctx->mode) {
    case 0: /* canonical negative/zero/positive signs */
        break;
    case 1: /* upstream-supported boolean style: true means a sorts after b */
        result = result > 0;
        break;
    case 2: /* extreme but sign-equivalent comparator outputs */
        if (result > 0)
            result = INT_MAX;
        else if (result < 0)
            result = INT_MIN;
        break;
    default:
        result = INT_MIN;
        break;
    }

    if (ctx->count < MAX_EVENTS) {
        struct cmp_event *event = &ctx->events[ctx->count];
        event->a_index = na->index;
        event->b_index = nb->index;
        event->a_value = na->value;
        event->b_value = nb->value;
        event->result = result;
    }
    ctx->count++;
    return result;
}

static void init_list(struct list_head *head)
{
    head->next = head;
    head->prev = head;
}

static void add_tail(struct list_head *head, struct list_head *link)
{
    link->next = head;
    link->prev = head->prev;
    head->prev->next = link;
    head->prev = link;
}

static uint32_t xorshift32(uint32_t *state)
{
    uint32_t x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    return x;
}

static int value_for(int pattern, size_t len, size_t pos, uint32_t random)
{
    switch (pattern) {
    case 0: /* ascending */
        return (int)pos;
    case 1: /* descending */
        return (int)(len - pos);
    case 2: /* all equal */
        return 17;
    case 3: /* duplicate triples, input order within each key reversed */
        return (int)((len - pos) / 3);
    case 4: /* sawtooth */
        return (int)((pos % 7) * 31 + (pos / 7) % 5);
    case 5: /* deterministic pseudo-random */
        return (int)(random & 0xff);
    case 6: /* mostly ascending with adjacent inversion pairs */
        return (int)(pos ^ 1);
    default:
        return (int)random;
    }
}

static void prepare(struct test_node *nodes, struct list_head *head, size_t len,
                    int pattern, int mode)
{
    uint32_t state = 0x9e3779b9u ^ (uint32_t)(len * 2654435761u) ^
                     (uint32_t)(pattern * 97 + mode * 13);
    size_t i;

    init_list(head);
    for (i = 0; i < len; i++) {
        uint32_t random = xorshift32(&state);
        nodes[i].value = value_for(pattern, len, i, random);
        nodes[i].serial = (int)i;
        nodes[i].index = (int)i;
        nodes[i].pad = 0;
        add_tail(head, &nodes[i].link);
    }
}

static void verify_final_list(const char *which, struct test_node *nodes,
                              struct list_head *head, size_t len,
                              int pattern, int mode, int implementation)
{
    struct list_head *link;
    size_t pos;

    (void)which;
    (void)implementation;

    if ((len == 0 && (head->next != head || head->prev != head)) ||
        (len != 0 && (head->next == head || head->prev == head))) {
        checks++;
        note_failure("sentinel endpoint consistency", len, pattern, mode);
        return;
    }
    checks++;

    link = head->next;
    for (pos = 0; pos < len; pos++) {
        struct test_node *node;
        if (link == head) {
            checks++;
            note_failure("early circular return in forward walk", len, pattern, mode);
            return;
        }
        node = (struct test_node *)((char *)link - offsetof(struct test_node, link));
        checks++;
        if (node < nodes || node >= nodes + len || node->serial < 0 ||
            (size_t)node->serial >= len) {
            note_failure("forward node identity outside input population", len, pattern, mode);
            return;
        }
        if (link->prev == NULL || link->next == NULL) {
            checks++;
            note_failure("null final circular link", len, pattern, mode);
            return;
        }
        checks++;
        link = link->next;
    }
    checks++;
    if (link != head) {
        note_failure("forward walk length", len, pattern, mode);
        return;
    }

    link = head->prev;
    for (pos = 0; pos < len; pos++) {
        if (link == head) {
            checks++;
            note_failure("early circular return in backward walk", len, pattern, mode);
            return;
        }
        checks++;
        link = link->prev;
    }
    checks++;
    if (link != head)
        note_failure("backward walk length", len, pattern, mode);
}

static void run_case(size_t len, int pattern, int mode)
{
    struct test_node *oracle_nodes = calloc(len ? len : 1, sizeof(*oracle_nodes));
    struct test_node *rust_nodes = calloc(len ? len : 1, sizeof(*rust_nodes));
    struct list_head oracle_head;
    struct list_head rust_head;
    struct cmp_ctx oracle_ctx = { .magic = CTX_MAGIC, .mode = mode };
    struct cmp_ctx rust_ctx = { .magic = CTX_MAGIC, .mode = mode };
    size_t i;

    if (!oracle_nodes || !rust_nodes) {
        fprintf(stderr, "allocation failure\n");
        exit(2);
    }

    prepare(oracle_nodes, &oracle_head, len, pattern, mode);
    prepare(rust_nodes, &rust_head, len, pattern, mode);

    list_sort_oracle(&oracle_ctx, &oracle_head, compare_nodes);
    list_sort(&rust_ctx, &rust_head, compare_nodes);

    checks++;
    if (oracle_ctx.count != rust_ctx.count)
        note_failure("comparator event count", len, pattern, mode);
    else {
        size_t limit = oracle_ctx.count < MAX_EVENTS ? oracle_ctx.count : MAX_EVENTS;
        for (i = 0; i < limit; i++) {
            checks++;
            if (memcmp(&oracle_ctx.events[i], &rust_ctx.events[i],
                       sizeof(struct cmp_event)) != 0) {
                note_failure("comparator event stream", len, pattern, mode);
                break;
            }
        }
    }

    verify_final_list("oracle", oracle_nodes, &oracle_head, len, pattern, mode, 0);
    verify_final_list("rust", rust_nodes, &rust_head, len, pattern, mode, 1);

    /* Compare exact forward output identity order.  Because serial is the
     * input position, matching serial sequences also proves stability and the
     * same duplicate resolution; values are compared independently.
     */
    {
        struct list_head *oa = oracle_head.next;
        struct list_head *ra = rust_head.next;
        for (i = 0; i < len; i++) {
            struct test_node *on = (struct test_node *)((char *)oa - offsetof(struct test_node, link));
            struct test_node *rn = (struct test_node *)((char *)ra - offsetof(struct test_node, link));
            checks++;
            if (on->serial != rn->serial || on->value != rn->value ||
                on->index != rn->index) {
                note_failure("forward output order", len, pattern, mode);
                break;
            }
            oa = oa->next;
            ra = ra->next;
        }
    }

    /* Compare exact backward order as a direct check on restored prev links. */
    {
        struct list_head *oa = oracle_head.prev;
        struct list_head *ra = rust_head.prev;
        for (i = 0; i < len; i++) {
            struct test_node *on = (struct test_node *)((char *)oa - offsetof(struct test_node, link));
            struct test_node *rn = (struct test_node *)((char *)ra - offsetof(struct test_node, link));
            checks++;
            if (on->serial != rn->serial || on->value != rn->value ||
                on->index != rn->index) {
                note_failure("backward output order", len, pattern, mode);
                break;
            }
            oa = oa->prev;
            ra = ra->prev;
        }
    }

    free(oracle_nodes);
    free(rust_nodes);
}

int main(void)
{
    static const size_t deep_lengths[] = {
        255, 256, 257, 511, 512, 513, 1024, 1500, 2048,
    };
    size_t len;
    size_t i;
    int pattern;
    int mode;

    for (len = 0; len <= 160; len++) {
        for (pattern = 0; pattern <= 6; pattern++) {
            for (mode = 0; mode <= 2; mode++)
                run_case(len, pattern, mode);
        }
    }

    for (i = 0; i < sizeof(deep_lengths) / sizeof(deep_lengths[0]); i++) {
        for (pattern = 0; pattern <= 6; pattern += 2) {
            for (mode = 0; mode <= 2; mode++)
                run_case(deep_lengths[i], pattern, mode);
        }
    }

    printf("list_sort differential: checks=%llu failures=%llu\n",
           (unsigned long long)checks, (unsigned long long)failures);
    return failures ? EXIT_FAILURE : EXIT_SUCCESS;
}
