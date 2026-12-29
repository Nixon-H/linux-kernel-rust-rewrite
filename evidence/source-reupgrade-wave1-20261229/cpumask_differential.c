// SPDX-License-Identifier: GPL-2.0
/* Host-only differential harness for the active-configuration lib/cpumask
 * object.  The x86-64 userspace GS base is zero on this host, so the objects'
 * `%gs`-based current-CPU accesses resolve to their linked `.data..percpu`
 * storage just as they resolve to per-CPU storage in the kernel.  This does
 * not validate true multi-CPU placement; it does exact sequential behavioral
 * differential validation of all three exported functions and their precise
 * out-of-line find-bit fallback call streams.  SMP runtime evidence comes
 * from the boot/stress ladder.  Not part of the kernel build.
 */
#include <asm/prctl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <unistd.h>

struct cpumask {
    unsigned long bits[1];
};

struct atomic_t {
    int counter;
};

/* Runtime state consumed by both objects. */
unsigned int nr_cpu_ids;
struct cpumask __cpu_online_mask;
struct atomic_t __num_online_cpus;

#define MAX_FIND_EVENTS 4096

struct find_event {
    int implementation;
    int kind;
    unsigned long size;
    unsigned long result;
};

static struct find_event find_events[MAX_FIND_EVENTS];
static size_t find_event_count;
static int active_implementation;
static uint64_t checks;
static uint64_t failures;

static void record_find_event(int kind, unsigned long size, unsigned long result)
{
    if (find_event_count < MAX_FIND_EVENTS) {
        struct find_event *event = &find_events[find_event_count];
        event->implementation = active_implementation;
        event->kind = kind;
        event->size = size;
        event->result = result;
    }
    find_event_count++;
}

static int test_bit_value(unsigned long bit, const unsigned long *addr)
{
    return (addr[bit / (8 * sizeof(unsigned long))] &
            (1ul << (bit % (8 * sizeof(unsigned long))))) != 0;
}

/* Behavior-equivalent host implementations of the upstream out-of-line bit
 * helpers.  The oracle composition only reaches these helpers for runtime
 * wrap sizes in this unit; exact search behavior, not codegen, is the contract.
 */
unsigned long _find_first_bit(const unsigned long *addr, unsigned long size)
{
    unsigned long bit;

    for (bit = 0; bit < size; bit++) {
        if (test_bit_value(bit, addr)) {
            record_find_event(1, size, bit);
            return bit;
        }
    }
    record_find_event(1, size, size);
    return size;
}

unsigned long _find_first_and_bit(const unsigned long *addr1,
                                  const unsigned long *addr2,
                                  unsigned long size)
{
    unsigned long bit;

    for (bit = 0; bit < size; bit++) {
        if (test_bit_value(bit, addr1) && test_bit_value(bit, addr2)) {
            record_find_event(2, size, bit);
            return bit;
        }
    }
    record_find_event(2, size, size);
    return size;
}

extern unsigned int cpumask_local_spread_oracle(unsigned int i, int node);
extern unsigned int cpumask_any_and_distribute_oracle(const struct cpumask *src1p,
                                                      const struct cpumask *src2p);
extern unsigned int cpumask_any_distribute_oracle(const struct cpumask *srcp);

extern unsigned int cpumask_local_spread(unsigned int i, int node);
extern unsigned int cpumask_any_and_distribute(const struct cpumask *src1p,
                                               const struct cpumask *src2p);
extern unsigned int cpumask_any_distribute(const struct cpumask *srcp);

static void note_failure(const char *what)
{
    if (failures < 20)
        fprintf(stderr, "cpumask mismatch: %s\n", what);
    failures++;
}

static void compare_find_events(const char *phase)
{
    size_t oracle_count = 0;
    size_t rust_count = 0;
    size_t oracle_pos = 0;
    size_t rust_pos = 0;
    size_t i;

    for (i = 0; i < find_event_count && i < MAX_FIND_EVENTS; i++) {
        if (find_events[i].implementation == 0)
            oracle_count++;
        else if (find_events[i].implementation == 1)
            rust_count++;
    }

    checks++;
    if (oracle_count != rust_count) {
        note_failure(phase);
        return;
    }

    for (;;) {
        struct find_event *oracle = NULL;
        struct find_event *rust = NULL;

        while (oracle_pos < find_event_count && oracle_pos < MAX_FIND_EVENTS) {
            if (find_events[oracle_pos].implementation == 0) {
                oracle = &find_events[oracle_pos++];
                break;
            }
            oracle_pos++;
        }
        while (rust_pos < find_event_count && rust_pos < MAX_FIND_EVENTS) {
            if (find_events[rust_pos].implementation == 1) {
                rust = &find_events[rust_pos++];
                break;
            }
            rust_pos++;
        }

        if (!oracle && !rust)
            break;
        checks++;
        if (!oracle || !rust || oracle->kind != rust->kind ||
            oracle->size != rust->size || oracle->result != rust->result) {
            note_failure(phase);
            return;
        }
    }
}

static void clear_find_events(void)
{
    find_event_count = 0;
    memset(find_events, 0, sizeof(find_events));
}

static void local_spread_matrix(void)
{
    static const unsigned int inputs[] = {
        0, 1, 2, 3, 4, 7, 31, 255, 0x7fffffffu, 0x80000000u, 0xffffffffu,
    };
    static const int nodes[] = { -1, 0, 1, 4096 };
    unsigned int online_count;
    unsigned int ids;
    unsigned long mask;
    size_t input_index;
    size_t node_index;

    for (ids = 1; ids <= 2; ids++) {
        for (online_count = 1; online_count <= 2; online_count++) {
            for (mask = 0; mask < 16; mask++) {
                nr_cpu_ids = ids;
                __num_online_cpus.counter = (int)online_count;
                __cpu_online_mask.bits[0] = mask;
                for (input_index = 0; input_index < sizeof(inputs) / sizeof(inputs[0]); input_index++) {
                    for (node_index = 0; node_index < sizeof(nodes) / sizeof(nodes[0]); node_index++) {
                        unsigned int oracle = cpumask_local_spread_oracle(inputs[input_index],
                                                                          nodes[node_index]);
                        unsigned int rust = cpumask_local_spread(inputs[input_index],
                                                                 nodes[node_index]);
                        checks++;
                        if (oracle != rust)
                            note_failure("cpumask_local_spread result");
                    }
                }
            }
        }
    }
}

static void distribution_pair(const struct cpumask *mask1,
                              const struct cpumask *mask2,
                              unsigned int ids,
                              int use_and)
{
    unsigned int oracle;
    unsigned int rust;

    nr_cpu_ids = ids;
    clear_find_events();

    active_implementation = 0;
    if (use_and)
        oracle = cpumask_any_and_distribute_oracle(mask1, mask2);
    else
        oracle = cpumask_any_distribute_oracle(mask1);

    active_implementation = 1;
    if (use_and)
        rust = cpumask_any_and_distribute(mask1, mask2);
    else
        rust = cpumask_any_distribute(mask1);

    active_implementation = -1;
    checks++;
    if (oracle != rust)
        note_failure(use_and ? "cpumask_any_and_distribute result" :
                     "cpumask_any_distribute result");
    compare_find_events(use_and ? "and-distribute find-bit event stream" :
                        "distribute find-bit event stream");
}

static void distribution_sequences(void)
{
    static const unsigned long patterns[] = {
        0x0, 0x1, 0x2, 0x3, 0x4, 0x8, 0xf, 0xfffffffffffffffful,
    };
    struct cpumask mask1;
    struct cpumask mask2;
    unsigned int round;
    unsigned int first;
    unsigned int second;
    unsigned int ids;

    /* Deliberately interleave any/any-and, mask populations, high-bit garbage,
     * empty intersections, and runtime nr_cpu_ids mutations.  The per-object
     * percpu state is initially zero in both implementations; identical state
     * machines therefore produce identical long sequences without needing a
     * state reset hook.  Repeats cycle through prev=0/1/offset-wrap cases and
     * exercise both direct scans and runtime-sized out-of-line fallbacks.
     */
    for (round = 0; round < 20000; round++) {
        first = (round * 5 + 1) % (sizeof(patterns) / sizeof(patterns[0]));
        second = (round * 3 + 2) % (sizeof(patterns) / sizeof(patterns[0]));
        ids = round % 5 == 0 ? 1 : 2;
        mask1.bits[0] = patterns[first];
        mask2.bits[0] = patterns[second];
        distribution_pair(&mask1, &mask2, ids, (round & 1) != 0);
    }
}

int main(void)
{
    unsigned long gs_base = 1;

    if (syscall(SYS_arch_prctl, ARCH_GET_GS, &gs_base) != 0 || gs_base != 0) {
        fprintf(stderr, "cpumask differential requires zero x86-64 userspace GS base; got %#lx\n",
                gs_base);
        return EXIT_FAILURE;
    }

    local_spread_matrix();
    distribution_sequences();

    printf("cpumask differential: checks=%llu failures=%llu\n",
           (unsigned long long)checks, (unsigned long long)failures);
    return failures ? EXIT_FAILURE : EXIT_SUCCESS;
}
