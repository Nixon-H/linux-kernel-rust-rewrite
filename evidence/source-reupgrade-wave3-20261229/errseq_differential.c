// SPDX-License-Identifier: GPL-2.0
/* Host-only adversarial differential harness for lib/errseq.  It executes the
 * renamed pristine C oracle object and the genuine Rust object on identical
 * errseq words and compares return values plus complete post-operation state.
 * Validation-only tooling; not part of the kernel build.
 */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

typedef uint32_t errseq_t;

extern errseq_t errseq_set_oracle(errseq_t *eseq, int err);
extern errseq_t errseq_sample_oracle(errseq_t *eseq);
extern int errseq_check_oracle(errseq_t *eseq, errseq_t since);
extern int errseq_check_and_advance_oracle(errseq_t *eseq, errseq_t *since);

extern errseq_t errseq_set(errseq_t *eseq, int err);
extern errseq_t errseq_sample(errseq_t *eseq);
extern int errseq_check(errseq_t *eseq, errseq_t since);
extern int errseq_check_and_advance(errseq_t *eseq, errseq_t *since);

#define ERRSEQ_SEEN 0x1000U
#define ERRSEQ_CTR_INC 0x2000U
#define ERRNO_MASK 0x0fffU
#define STATE_CAP 320U

static uint64_t checks;
static uint64_t failures;

static void mismatch(const char *phase, const char *what, uint64_t a, uint64_t b)
{
    if (failures < 30)
        fprintf(stderr, "errseq mismatch: phase=%s what=%s oracle=%llx rust=%llx\n",
                phase, what, (unsigned long long)a, (unsigned long long)b);
    failures++;
}

static void expect_u64(uint64_t a, uint64_t b, const char *phase, const char *what)
{
    checks++;
    if (a != b)
        mismatch(phase, what, a, b);
}

static uint64_t rng_state = 0x243f6a8885a308d3ULL;

static uint64_t rnd64(void)
{
    uint64_t x = rng_state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    rng_state = x;
    return x * 0x2545f4914f6cdd1dULL;
}

static size_t build_states(errseq_t states[STATE_CAP])
{
    static const uint32_t counters[] = {
        0x00000U, 0x00001U, 0x00002U, 0x15555U, 0x40000U,
        0x7fffeU, 0x7ffffU, 0x2aaabU,
    };
    static const uint32_t errnos[] = {
        0x000U, 0x001U, 0x002U, 0x555U, 0xffeU, 0xfffU,
    };
    size_t n = 0;
    size_t c, s, e;

    /* Systematically cover the errno field, SEEN bit, and counter field,
     * including counter values adjacent to u32 wraparound.
     */
    for (c = 0; c < sizeof(counters) / sizeof(counters[0]); c++) {
        for (s = 0; s < 2; s++) {
            for (e = 0; e < sizeof(errnos) / sizeof(errnos[0]); e++) {
                states[n++] = (counters[c] << 13) |
                              (s ? ERRSEQ_SEEN : 0) | errnos[e];
            }
        }
    }

    /* Explicit edge spellings: unseen/seen extremes, counter-boundary and
     * wraparound-adjacent bit patterns.
     */
    states[n++] = 0x00000000U;
    states[n++] = 0x00000fffU;
    states[n++] = 0x00001000U;
    states[n++] = 0x00001fffU;
    states[n++] = 0x00002000U;
    states[n++] = 0xffffdfffU;
    states[n++] = 0xffffe000U;
    states[n++] = 0xffffe001U;
    states[n++] = 0xffffefffU;
    states[n++] = 0xfffff000U;
    states[n++] = 0xfffff001U;
    states[n++] = 0xfffffffeU;
    states[n++] = 0xffffffffU;
    states[n++] = 0x7fffffffU;
    states[n++] = 0x80000000U;
    states[n++] = 0x80001fffU;
    states[n++] = 0xaaaa5555U;
    states[n++] = 0x5555aaaaU;

    while (n < STATE_CAP)
        states[n++] = (errseq_t)rnd64();

    return n;
}

struct op_pair {
    errseq_t oseq;
    errseq_t rseq;
    errseq_t osince;
    errseq_t rsince;
};

static void pair_init(struct op_pair *p, errseq_t state, errseq_t since)
{
    p->oseq = state;
    p->rseq = state;
    p->osince = since;
    p->rsince = since;
}

static void compare_pair(const struct op_pair *p, const char *phase)
{
    expect_u64(p->oseq, p->rseq, phase, "eseq-final");
    expect_u64(p->osince, p->rsince, phase, "since-final");
}

static void differential_matrix(const errseq_t *states, size_t n)
{
    static const int errs[] = {
        -1, -2, -3, -17, -512, -4095,
        -4096, -4097, -10000, -2147483647,
        0, 1, 2, 4095, 4096, 2147483647,
    };
    size_t si, ti, ei;

    for (si = 0; si < n; si++) {
        /* Sample has no state effect but its SEEN-dependent return value is
         * part of the exact state machine.
         */
        {
            struct op_pair p;
            errseq_t os, rs;
            pair_init(&p, states[si], 0);
            os = errseq_sample_oracle(&p.oseq);
            rs = errseq_sample(&p.rseq);
            expect_u64(os, rs, "matrix-sample", "sample-return");
            compare_pair(&p, "matrix-sample");
        }

        for (ti = 0; ti < n; ti++) {
            struct op_pair p;
            int oe, re;

            pair_init(&p, states[si], states[ti]);
            oe = errseq_check_oracle(&p.oseq, p.osince);
            re = errseq_check(&p.rseq, p.rsince);
            expect_u64((uint32_t)oe, (uint32_t)re, "matrix-check", "check-return-bits");
            compare_pair(&p, "matrix-check");

            pair_init(&p, states[si], states[ti]);
            oe = errseq_check_and_advance_oracle(&p.oseq, &p.osince);
            re = errseq_check_and_advance(&p.rseq, &p.rsince);
            expect_u64((uint32_t)oe, (uint32_t)re,
                       "matrix-check-advance", "advance-return-bits");
            compare_pair(&p, "matrix-check-advance");
        }

        for (ei = 0; ei < sizeof(errs) / sizeof(errs[0]); ei++) {
            struct op_pair p;
            errseq_t ov, rv;
            pair_init(&p, states[si], 0);
            ov = errseq_set_oracle(&p.oseq, errs[ei]);
            rv = errseq_set(&p.rseq, errs[ei]);
            expect_u64(ov, rv, "matrix-set", "set-return");
            compare_pair(&p, "matrix-set");
        }
    }
}

static void differential_sequences(const errseq_t *states, size_t n)
{
    static const int valid_errs[] = {
        -1, -2, -3, -4, -5, -11, -16, -17, -22, -28,
        -95, -512, -1023, -2048, -4094, -4095,
    };
    size_t si;
    unsigned int round;

    rng_state = 0x9e3779b97f4a7c15ULL;
    for (si = 0; si < n; si++) {
        for (round = 0; round < 96; round++) {
            struct op_pair p;
            errseq_t osample, rsample;
            unsigned int step;

            pair_init(&p, states[si], 0);
            osample = errseq_sample_oracle(&p.oseq);
            rsample = errseq_sample(&p.rseq);
            expect_u64(osample, rsample, "sequence-init", "sample-return");
            p.osince = osample;
            p.rsince = rsample;

            for (step = 0; step < 48; step++) {
                uint64_t z = rnd64();
                unsigned int op = (unsigned int)(z % 7U);
                int err = valid_errs[(z >> 8) % (sizeof(valid_errs) / sizeof(valid_errs[0]))];

                if ((z & 0x4000U) && (step % 11U) == 0)
                    err = (int)(z & 1U); /* harmless invalid zero/one class */

                switch (op) {
                case 0:
                case 1: {
                    errseq_t ov = errseq_set_oracle(&p.oseq, err);
                    errseq_t rv = errseq_set(&p.rseq, err);
                    expect_u64(ov, rv, "sequence", "set-return");
                    break;
                }
                case 2: {
                    errseq_t ov = errseq_sample_oracle(&p.oseq);
                    errseq_t rv = errseq_sample(&p.rseq);
                    expect_u64(ov, rv, "sequence", "sample-return");
                    break;
                }
                case 3:
                case 4: {
                    int ov = errseq_check_oracle(&p.oseq, p.osince);
                    int rv = errseq_check(&p.rseq, p.rsince);
                    expect_u64((uint32_t)ov, (uint32_t)rv, "sequence", "check-return");
                    break;
                }
                default: {
                    int ov = errseq_check_and_advance_oracle(&p.oseq, &p.osince);
                    int rv = errseq_check_and_advance(&p.rseq, &p.rsince);
                    expect_u64((uint32_t)ov, (uint32_t)rv, "sequence", "advance-return");
                    break;
                }
                }
                compare_pair(&p, "sequence");
            }
        }
    }
}

static void focused_wraparound(void)
{
    static const errseq_t starts[] = {
        0xffffe000U | ERRSEQ_SEEN,
        0xffffe000U | ERRSEQ_SEEN | 1,
        0xffffe000U | ERRSEQ_SEEN | ERRNO_MASK,
        0xffffe000U,
        0xffffe000U | 1,
        0xffffffe0U,
        0xffffffffU,
    };
    static const int errs[] = { -1, -2, -4095 };
    size_t i, j;

    for (i = 0; i < sizeof(starts) / sizeof(starts[0]); i++) {
        for (j = 0; j < sizeof(errs) / sizeof(errs[0]); j++) {
            struct op_pair p;
            errseq_t os, rs;
            int oe, re;
            unsigned int k;

            pair_init(&p, starts[i], 0);
            os = errseq_sample_oracle(&p.oseq);
            rs = errseq_sample(&p.rseq);
            expect_u64(os, rs, "wrap", "initial-sample");
            p.osince = os;
            p.rsince = rs;

            /* Force the SEEN flag, then set repeatedly so the upper counter
             * crosses the u32 wrap boundary exactly as upstream unsigned
             * arithmetic requires.
             */
            oe = errseq_check_and_advance_oracle(&p.oseq, &p.osince);
            re = errseq_check_and_advance(&p.rseq, &p.rsince);
            expect_u64((uint32_t)oe, (uint32_t)re, "wrap", "advance-before-set");
            compare_pair(&p, "wrap");
            for (k = 0; k < 8; k++) {
                errseq_t ov = errseq_set_oracle(&p.oseq, errs[j]);
                errseq_t rv = errseq_set(&p.rseq, errs[j]);
                int oc = errseq_check_oracle(&p.oseq, p.osince);
                int rc = errseq_check(&p.rseq, p.rsince);
                expect_u64(ov, rv, "wrap", "set-return");
                expect_u64((uint32_t)oc, (uint32_t)rc, "wrap", "check-return");
                compare_pair(&p, "wrap");
            }
        }
    }
}

int main(void)
{
    errseq_t states[STATE_CAP];
    size_t n = build_states(states);

    differential_matrix(states, n);
    differential_sequences(states, n);
    focused_wraparound();

    printf("errseq differential: states=%zu checks=%llu failures=%llu\n",
           n, (unsigned long long)checks, (unsigned long long)failures);
    return failures ? 1 : 0;
}
