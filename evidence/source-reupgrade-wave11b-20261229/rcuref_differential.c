// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential and concurrency harness for lib/rcuref.  It executes
 * the exact machine code in the renamed GCC oracle object and in the genuine
 * Rust object.  Neither implementation has any externs, so the comparison is a
 * direct bit-for-bit state-machine check over the zone-boundary input classes,
 * plus a true-concurrency invariant run.  Not part of the kernel build.
 *
 * Zone contract (unsigned):
 *   ONEREF 0  MAXREF 0x7fffffff  SATURATED 0xa0000000  RELEASED 0xc0000000
 *   DEAD 0xe0000000  NOREF 0xffffffff
 */
#include <pthread.h>
#include <sched.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

typedef uint32_t rcuref_word;

extern bool rcuref_get_slowpath_oracle(rcuref_word *ref);
extern bool rcuref_put_slowpath_oracle(rcuref_word *ref, unsigned int cnt);
extern bool rcuref_get_slowpath(rcuref_word *ref);
extern bool rcuref_put_slowpath(rcuref_word *ref, unsigned int cnt);

#define RCUREF_MAXREF    0x7fffffffu
#define RCUREF_SATURATED 0xa0000000u
#define RCUREF_RELEASED  0xc0000000u
#define RCUREF_DEAD      0xe0000000u
#define RCUREF_NOREF     0xffffffffu

static uint64_t checks;
static uint64_t failures;

static void note_failure(const char *what, uint32_t input, uint32_t cnt_arg,
                         uint64_t oracle, uint64_t rust)
{
    if (failures < 40) {
        fprintf(stderr,
                "rcuref mismatch: %s input=0x%x cnt=0x%x oracle=0x%llx rust=0x%llx\n",
                what, input, cnt_arg,
                (unsigned long long)oracle, (unsigned long long)rust);
    }
    failures++;
}

/* Independent harness model of the upstream state machine, written directly
 * from lib/rcuref.c in the 7.3.7 tree.  WARN_ONCE evaluates but does not
 * change state in the active configuration.
 */
static bool model_get(uint32_t *word)
{
    uint32_t cnt = *word;

    if (cnt >= RCUREF_RELEASED) {
        *word = RCUREF_DEAD;
        return false;
    }
    if (cnt > RCUREF_MAXREF)
        *word = RCUREF_SATURATED;
    return true;
}

static bool model_put(uint32_t *word, uint32_t cnt)
{
    if (cnt == RCUREF_NOREF) {
        /* The single release cmpxchg succeeds only when the memory word is
         * still NOREF; any concurrent elevation or an already-advanced word
         * makes it fail with no retry, exactly like upstream. */
        if (*word == RCUREF_NOREF) {
            *word = RCUREF_DEAD;
            return true;
        }
        return false;
    }
    if (cnt >= RCUREF_RELEASED) {
        *word = RCUREF_DEAD;
        return false;
    }
    if (cnt > RCUREF_MAXREF)
        *word = RCUREF_SATURATED;
    return false;
}

struct result {
    bool ret;
    uint32_t word;
};

static void compare_get(uint32_t input)
{
    rcuref_word oracle = input;
    rcuref_word rust = input;
    uint32_t model_word = input;
    struct result ro = { rcuref_get_slowpath_oracle(&oracle), 0 };
    struct result rr = { rcuref_get_slowpath(&rust), 0 };
    bool model_ret = model_get(&model_word);

    ro.word = oracle;
    rr.word = rust;

    checks++;
    if (ro.word != rr.word)
        note_failure("get final-word", input, 0, ro.word, rr.word);
    checks++;
    if (ro.ret != rr.ret)
        note_failure("get return", input, 0, ro.ret, rr.ret);
    checks++;
    if (ro.word != model_word)
        note_failure("get model-word", input, 0, ro.word, model_word);
    checks++;
    if ((bool)ro.ret != model_ret)
        note_failure("get model-return", input, 0, ro.ret, model_ret);
}

static void compare_put(uint32_t input, uint32_t cnt)
{
    rcuref_word oracle = input;
    rcuref_word rust = input;
    uint32_t model_word = input;
    bool ro_ret = rcuref_put_slowpath_oracle(&oracle, cnt);
    bool rr_ret = rcuref_put_slowpath(&rust, cnt);
    bool model_ret = model_put(&model_word, cnt);

    checks++;
    if (oracle != rust)
        note_failure("put final-word", input, cnt, oracle, rust);
    checks++;
    if (ro_ret != rr_ret)
        note_failure("put return", input, cnt, ro_ret, rr_ret);
    checks++;
    if (oracle != model_word)
        note_failure("put model-word", input, cnt, oracle, model_word);
    checks++;
    if (ro_ret != model_ret)
        note_failure("put model-return", input, cnt, ro_ret, model_ret);
}

static const uint32_t zone_inputs[] = {
    0x00000000u, 0x00000001u, 0x00000002u, 0x40000000u,
    0x7ffffffeu, 0x7fffffffu,              /* MAXREF boundary */
    0x80000000u, 0x9fffffffu,
    0xa0000000u, 0xa0000001u,              /* SATURATED and past */
    0xbfffffffu,
    0xc0000000u, 0xc0000001u,              /* RELEASED boundary */
    0xdfffffffu,
    0xe0000000u, 0xe0000001u, 0xe0000002u, /* DEAD and DEAD+n race shapes */
    0xefffffffu,
    0xfffffffdu, 0xfffffffeu, 0xffffffffu, /* NOREF boundary */
};

/* True-concurrency invariant run exploiting the single-cmpxchg/no-retry
 * contract: N threads race put_slowpath(word, NOREF) on a word reset to NOREF.
 * Exactly one cmpxchg may succeed per round — the winner flips the word to
 * DEAD, every other attempt observes a mismatch and returns false with no
 * retry.  The per-round invariants are exact: exactly one winner and a final
 * word of exactly DEAD.  Any double-win or retry behaviour in either
 * implementation violates them.
 */
#define RACE_THREADS 8

struct race_state {
    rcuref_word *word;
    int use_oracle;
    unsigned long won;
};

static void *race_put_worker(void *arg)
{
    struct race_state *state = arg;

    if (state->use_oracle) {
        if (rcuref_put_slowpath_oracle(state->word, RCUREF_NOREF))
            state->won = 1;
    } else {
        if (rcuref_put_slowpath(state->word, RCUREF_NOREF))
            state->won = 1;
    }
    return NULL;
}

static void run_race(int use_oracle, const char *name)
{
    const unsigned int rounds = 20000;
    unsigned long total_won = 0;

    for (unsigned int round = 0; round < rounds; round++) {
        rcuref_word word = RCUREF_NOREF;
        pthread_t threads[RACE_THREADS];
        struct race_state states[RACE_THREADS];
        unsigned long round_won = 0;

        for (int t = 0; t < RACE_THREADS; t++) {
            states[t].word = &word;
            states[t].use_oracle = use_oracle;
            states[t].won = 0;
            if (pthread_create(&threads[t], NULL, race_put_worker, &states[t]) != 0) {
                fprintf(stderr, "pthread_create failed\n");
                exit(2);
            }
        }
        for (int t = 0; t < RACE_THREADS; t++) {
            pthread_join(threads[t], NULL);
            round_won += states[t].won;
        }
        total_won += round_won;
        uint32_t final = __atomic_load_n(&word, __ATOMIC_RELAXED);
        checks++;
        if (round_won != 1)
            note_failure("race exactly-one-winner", round, 0, round_won, 1);
        checks++;
        if (final != RCUREF_DEAD)
            note_failure("race final DEAD", round, 0, final, RCUREF_DEAD);
    }
    if (!rounds)
        total_won = 0;
    fprintf(stderr, "rcuref race(%s): %u rounds, %lu total wins\n",
            name, rounds, total_won);
}

int main(void)
{
    /* Sequential zone-boundary sweep: get slowpath. */
    for (size_t i = 0; i < sizeof(zone_inputs) / sizeof(zone_inputs[0]); i++)
        compare_get(zone_inputs[i]);

    /* Pseudorandom sweep across the whole dword space. */
    uint64_t rng = 0x243f6a8885a308d3ULL;
    for (unsigned int i = 0; i < 200000; i++) {
        rng = rng * 6364136223846793005ULL + 1442695040888963407ULL;
        compare_get((uint32_t)(rng >> 32));
    }

    /* Put slowpath: cnt argument classes — the value the fastpath decrement
     * produced — crossed with the actual word content, which can differ from
     * cnt only under concurrency, but the function must behave exactly for
     * every combination because upstream never assumes otherwise.
     */
    for (size_t i = 0; i < sizeof(zone_inputs) / sizeof(zone_inputs[0]); i++) {
        for (size_t j = 0; j < sizeof(zone_inputs) / sizeof(zone_inputs[0]); j++)
            compare_put(zone_inputs[i], zone_inputs[j]);
    }
    for (unsigned int i = 0; i < 200000; i++) {
        rng = rng * 6364136223846793005ULL + 1442695040888963407ULL;
        uint32_t a = (uint32_t)(rng >> 32);
        rng = rng * 6364136223846793005ULL + 1442695040888963407ULL;
        uint32_t b = (uint32_t)(rng >> 32);
        compare_put(a, b);
    }

    run_race(1, "oracle");
    run_race(0, "rust");

    fprintf(stderr, "rcuref differential: %llu checks, %llu failures\n",
            (unsigned long long)checks, (unsigned long long)failures);
    if (failures) {
        fprintf(stderr, "FAIL\n");
        return 1;
    }
    fprintf(stderr, "PASS\n");
    return 0;
}
