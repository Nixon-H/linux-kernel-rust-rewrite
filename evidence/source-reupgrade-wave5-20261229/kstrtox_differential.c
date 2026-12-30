// SPDX-License-Identifier: GPL-2.0
/* Host differential harness for Linux lib/kstrtox.c oracle vs genuine Rust.
 * Validation-only; not part of the kernel build.  The oracle and Rust objects
 * are co-linked after oracle public symbols are renamed, so both execute their
 * exact object machine code against the same extern composition.
 */
#define _GNU_SOURCE
#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include <limits.h>
#include <stdbool.h>

#define MAX_EVENTS 256

struct event {
    int kind;
    uint64_t a, b, c;
};

static struct event events[MAX_EVENTS];
static struct event oracle_events[MAX_EVENTS];
static size_t nevents, oracle_nevents;
static int event_overflow, oracle_event_overflow;
static unsigned long long checks;
static unsigned long long failures;
static const char *cur_input;
static unsigned int cur_base;
static unsigned int cur_scale;
static size_t cur_count;
static int cur_case;
static int copy_mode;

static void event_log(int kind, uint64_t a, uint64_t b, uint64_t c)
{
    if (nevents < MAX_EVENTS) {
        events[nevents].kind = kind;
        events[nevents].a = a;
        events[nevents].b = b;
        events[nevents].c = c;
    } else {
        event_overflow = 1;
    }
    nevents++;
}

static void events_reset(void)
{
    nevents = 0;
    event_overflow = 0;
}

static void events_capture_oracle(void)
{
    oracle_nevents = nevents;
    oracle_event_overflow = event_overflow;
    if (oracle_nevents > MAX_EVENTS)
        oracle_nevents = MAX_EVENTS;
    memcpy(oracle_events, events, oracle_nevents * sizeof(oracle_events[0]));
}

static void fail_values(const char *what, unsigned long long a, unsigned long long b)
{
    if (failures < 60) {
        fprintf(stderr,
                "FAIL %s: oracle=%llu rust=%llu input='%s' base=%u scale=%u count=%zu case=%d\n",
                what, a, b, cur_input ? cur_input : "<null>", cur_base, cur_scale,
                cur_count, cur_case);
    }
    failures++;
}

static void check_u64(const char *what, uint64_t a, uint64_t b)
{
    checks++;
    if (a != b)
        fail_values(what, a, b);
}

static void check_bytes(const char *what, const void *a, const void *b, size_t len)
{
    checks++;
    if (memcmp(a, b, len) != 0) {
        unsigned long long av = 0, bv = 0;
        memcpy(&av, a, len < sizeof(av) ? len : sizeof(av));
        memcpy(&bv, b, len < sizeof(bv) ? len : sizeof(bv));
        fail_values(what, av, bv);
    }
}

static void check_events(const char *what)
{
    size_t n = nevents < oracle_nevents ? nevents : oracle_nevents;
    size_t i;

    checks++;
    if (event_overflow != oracle_event_overflow || nevents != oracle_nevents) {
        fail_values(what, oracle_nevents, nevents);
        return;
    }
    for (i = 0; i < n; i++) {
        if (events[i].kind != oracle_events[i].kind ||
            events[i].a != oracle_events[i].a ||
            events[i].b != oracle_events[i].b ||
            events[i].c != oracle_events[i].c) {
            fail_values(what, i, (uint64_t)events[i].kind);
            return;
        }
    }
}

/* Exact upstream ctype table contents (validation host copy). */
enum { _U = 0x01, _L = 0x02, _D = 0x04, _C = 0x08,
       _P = 0x10, _S = 0x20, _X = 0x40, _SP = 0x80 };
const unsigned char _ctype[] = {
_C,_C,_C,_C,_C,_C,_C,_C,
_C,_C|_S,_C|_S,_C|_S,_C|_S,_C|_S,_C,_C,
_C,_C,_C,_C,_C,_C,_C,_C,
_C,_C,_C,_C,_C,_C,_C,_C,
_S|_SP,_P,_P,_P,_P,_P,_P,_P,
_P,_P,_P,_P,_P,_P,_P,_P,
_D,_D,_D,_D,_D,_D,_D,_D,
_D,_D,_P,_P,_P,_P,_P,_P,
_P,_U|_X,_U|_X,_U|_X,_U|_X,_U|_X,_U|_X,_U,
_U,_U,_U,_U,_U,_U,_U,_U,
_U,_U,_U,_U,_U,_U,_U,_U,
_U,_U,_U,_P,_P,_P,_P,_P,
_P,_L|_X,_L|_X,_L|_X,_L|_X,_L|_X,_L|_X,_L,
_L,_L,_L,_L,_L,_L,_L,_L,
_L,_L,_L,_L,_L,_L,_L,_L,
_L,_L,_L,_P,_P,_P,_P,_C,
0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
_S|_SP,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,
_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,_P,
_U,_U,_U,_U,_U,_U,_U,_U,_U,_U,_U,_U,_U,_U,_U,_U,
_U,_U,_U,_U,_U,_U,_U,_P,_U,_U,_U,_U,_U,_U,_U,_L,
_L,_L,_L,_L,_L,_L,_L,_L,_L,_L,_L,_L,_L,_L,_L,_L,
_L,_L,_L,_L,_L,_L,_L,_P,_L,_L,_L,_L,_L,_L,_L,_L
};

/* Upstream lib/math/int_pow.c semantics, including unsigned wraparound. */
uint64_t int_pow(uint64_t base, unsigned int exp)
{
    uint64_t result = 1;
    uint64_t orig_base = base;
    unsigned int orig_exp = exp;

    while (exp) {
        if (exp & 1)
            result *= base;
        exp >>= 1;
        base *= base;
    }
    event_log(2, orig_base, orig_exp, result);
    return result;
}

/* Host model of the exact _copy_from_user extern.  mode 0 copies all bytes,
 * mode 1 models a complete fault, and mode 2 models a partial copy.  Uncopied
 * bytes are zero-padded as the upstream copy-from-user primitive requires.
 */
unsigned long _copy_from_user(void *to, const void *from, unsigned long n)
{
    unsigned long copied = n;
    unsigned long residual = 0;

    event_log(1, n, copy_mode, 0);
    if (copy_mode == 1) {
        copied = 0;
        residual = n;
    } else if (copy_mode == 2) {
        copied = n / 2;
        residual = n - copied;
    }
    if (copied)
        memcpy(to, from, copied);
    if (residual)
        memset((char *)to + copied, 0, residual);
    return residual;
}

/* Oracle-renamed implementation entry points. */
const char *_parse_integer_fixup_radix_oracle(const char *, unsigned int *);
unsigned int _parse_integer_limit_oracle(const char *, unsigned int,
                                         unsigned long long *, size_t,
                                         unsigned long long);
int kstrtoull_oracle(const char *, unsigned int, unsigned long long *);
int kstrtoll_oracle(const char *, unsigned int, long long *);
int _kstrtoul_oracle(const char *, unsigned int, unsigned long *);
int _kstrtol_oracle(const char *, unsigned int, long *);
int kstrtouint_oracle(const char *, unsigned int, unsigned int *);
int kstrtoint_oracle(const char *, unsigned int, int *);
int kstrtou16_oracle(const char *, unsigned int, uint16_t *);
int kstrtos16_oracle(const char *, unsigned int, int16_t *);
int kstrtou8_oracle(const char *, unsigned int, uint8_t *);
int kstrtos8_oracle(const char *, unsigned int, int8_t *);
int kstrtobool_oracle(const char *, bool *);
int kstrtoudec64_oracle(const char *, unsigned int, uint64_t *);
int kstrtodec64_oracle(const char *, unsigned int, int64_t *);
int kstrtobool_from_user_oracle(const char *, size_t, bool *);
int kstrtoull_from_user_oracle(const char *, size_t, unsigned int,
                               unsigned long long *);
int kstrtoll_from_user_oracle(const char *, size_t, unsigned int, long long *);
int kstrtoul_from_user_oracle(const char *, size_t, unsigned int,
                              unsigned long *);
int kstrtol_from_user_oracle(const char *, size_t, unsigned int, long *);
int kstrtouint_from_user_oracle(const char *, size_t, unsigned int,
                                unsigned int *);
int kstrtoint_from_user_oracle(const char *, size_t, unsigned int, int *);
int kstrtou16_from_user_oracle(const char *, size_t, unsigned int, uint16_t *);
int kstrtos16_from_user_oracle(const char *, size_t, unsigned int, int16_t *);
int kstrtou8_from_user_oracle(const char *, size_t, unsigned int, uint8_t *);
int kstrtos8_from_user_oracle(const char *, size_t, unsigned int, int8_t *);

/* Genuine Rust implementation entry points. */
const char *_parse_integer_fixup_radix(const char *, unsigned int *);
unsigned int _parse_integer_limit(const char *, unsigned int,
                                  unsigned long long *, size_t,
                                  unsigned long long);
int kstrtoull(const char *, unsigned int, unsigned long long *);
int kstrtoll(const char *, unsigned int, long long *);
int _kstrtoul(const char *, unsigned int, unsigned long *);
int _kstrtol(const char *, unsigned int, long *);
int kstrtouint(const char *, unsigned int, unsigned int *);
int kstrtoint(const char *, unsigned int, int *);
int kstrtou16(const char *, unsigned int, uint16_t *);
int kstrtos16(const char *, unsigned int, int16_t *);
int kstrtou8(const char *, unsigned int, uint8_t *);
int kstrtos8(const char *, unsigned int, int8_t *);
int kstrtobool(const char *, bool *);
int kstrtoudec64(const char *, unsigned int, uint64_t *);
int kstrtodec64(const char *, unsigned int, int64_t *);
int kstrtobool_from_user(const char *, size_t, bool *);
int kstrtoull_from_user(const char *, size_t, unsigned int,
                        unsigned long long *);
int kstrtoll_from_user(const char *, size_t, unsigned int, long long *);
int kstrtoul_from_user(const char *, size_t, unsigned int, unsigned long *);
int kstrtol_from_user(const char *, size_t, unsigned int, long *);
int kstrtouint_from_user(const char *, size_t, unsigned int, unsigned int *);
int kstrtoint_from_user(const char *, size_t, unsigned int, int *);
int kstrtou16_from_user(const char *, size_t, unsigned int, uint16_t *);
int kstrtos16_from_user(const char *, size_t, unsigned int, int16_t *);
int kstrtou8_from_user(const char *, size_t, unsigned int, uint8_t *);
int kstrtos8_from_user(const char *, size_t, unsigned int, int8_t *);

#define EVENTS_ORACLE_CALL(expr) \
    do { \
        events_reset(); \
        expr; \
        events_capture_oracle(); \
        events_reset(); \
    } while (0)

#define COMPARE_NUMERIC(rustfn, oraclefn, type, input, base) \
    do { \
        type oval, rval; \
        int orv, rrv; \
        memset(&oval, 0xa5, sizeof(oval)); \
        memset(&rval, 0xa5, sizeof(rval)); \
        EVENTS_ORACLE_CALL(orv = oraclefn(input, base, &oval)); \
        rrv = rustfn(input, base, &rval); \
        check_u64("numeric return", (uint32_t)orv, (uint32_t)rrv); \
        check_bytes("numeric result", &oval, &rval, sizeof(oval)); \
        check_events("numeric extern events"); \
    } while (0)

#define COMPARE_RADIX(input, initial_base) \
    do { \
        unsigned int obase = initial_base, rbase = initial_base; \
        const char *op, *rp; \
        EVENTS_ORACLE_CALL(op = _parse_integer_fixup_radix_oracle(input, &obase)); \
        rp = _parse_integer_fixup_radix(input, &rbase); \
        check_u64("radix return offset", (uint64_t)(op - input), (uint64_t)(rp - input)); \
        check_u64("radix mutated base", obase, rbase); \
        check_events("radix extern events"); \
    } while (0)

#define COMPARE_PARSE(input, base, max_chars, init) \
    do { \
        unsigned long long oval, rval; \
        unsigned int orv, rrv; \
        memset(&oval, 0xa5, sizeof(oval)); \
        memset(&rval, 0xa5, sizeof(rval)); \
        EVENTS_ORACLE_CALL(orv = _parse_integer_limit_oracle(input, base, &oval, max_chars, init)); \
        rrv = _parse_integer_limit(input, base, &rval, max_chars, init); \
        check_u64("parse-limit return", orv, rrv); \
        check_u64("parse-limit result", oval, rval); \
        check_events("parse-limit extern events"); \
    } while (0)

#define COMPARE_BOOL(input) \
    do { \
        bool oval, rval; \
        int orv, rrv; \
        memset(&oval, 0xa5, sizeof(oval)); \
        memset(&rval, 0xa5, sizeof(rval)); \
        EVENTS_ORACLE_CALL(orv = kstrtobool_oracle(input, &oval)); \
        rrv = kstrtobool(input, &rval); \
        check_u64("bool return", (uint32_t)orv, (uint32_t)rrv); \
        check_bytes("bool result", &oval, &rval, sizeof(oval)); \
        check_events("bool extern events"); \
    } while (0)

#define COMPARE_DEC64(input, scale) \
    do { \
        uint64_t ouval, ruval; \
        int64_t osval, rsval; \
        int orv, rrv; \
        memset(&ouval, 0xa5, sizeof(ouval)); \
        memset(&ruval, 0xa5, sizeof(ruval)); \
        EVENTS_ORACLE_CALL(orv = kstrtoudec64_oracle(input, scale, &ouval)); \
        rrv = kstrtoudec64(input, scale, &ruval); \
        check_u64("udec64 return", (uint32_t)orv, (uint32_t)rrv); \
        check_u64("udec64 result", ouval, ruval); \
        check_events("udec64 extern events"); \
        memset(&osval, 0xa5, sizeof(osval)); \
        memset(&rsval, 0xa5, sizeof(rsval)); \
        EVENTS_ORACLE_CALL(orv = kstrtodec64_oracle(input, scale, &osval)); \
        rrv = kstrtodec64(input, scale, &rsval); \
        check_u64("sdec64 return", (uint32_t)orv, (uint32_t)rrv); \
        check_bytes("sdec64 result", &osval, &rsval, sizeof(osval)); \
        check_events("sdec64 extern events"); \
    } while (0)

#define COMPARE_FROM_USER(rustfn, oraclefn, type, src, count, base) \
    do { \
        type oval, rval; \
        int orv, rrv; \
        memset(&oval, 0xa5, sizeof(oval)); \
        memset(&rval, 0xa5, sizeof(rval)); \
        EVENTS_ORACLE_CALL(orv = oraclefn((const char *)src, count, base, &oval)); \
        rrv = rustfn((const char *)src, count, base, &rval); \
        check_u64("from-user return", (uint32_t)orv, (uint32_t)rrv); \
        check_bytes("from-user result", &oval, &rval, sizeof(oval)); \
        check_events("from-user copy events"); \
    } while (0)

static void test_radix_matrix(void)
{
    static const char *inputs[] = {
        "", "0", "1", "00", "01", "07", "08", "0x", "0X", "0x0",
        "0Xf", "0xg", "0xz", "0x10", "0XFF", "0xdeadBEEF", "+0x10",
        "-0x10", " 0x10", "x10", "\x80", "\xff", "0\x80", "0x\x80"
    };
    static const unsigned int bases[] = { 0, 1, 2, 8, 10, 16, 17, UINT_MAX };
    size_t i, j;

    for (i = 0; i < sizeof(inputs) / sizeof(inputs[0]); i++) {
        for (j = 0; j < sizeof(bases) / sizeof(bases[0]); j++) {
            cur_input = inputs[i];
            cur_base = bases[j];
            cur_case = 1;
            COMPARE_RADIX(inputs[i], bases[j]);
        }
    }
}

static void test_parse_limit_matrix(void)
{
    static const char *inputs[] = {
        "", "0", "1", "7", "8", "9", "01234567", "0123456789",
        "abcdef", "ABCDEF", "deadBEEF", "zzzz", "18446744073709551615",
        "18446744073709551616", "18446744073709551617",
        "77777777777777777777777", "10000000000000000000000000000000000000000000000000000000000000000",
        "\x80", "1\x80", "\xff" "f"
    };
    static const unsigned int bases[] = { 0, 1, 2, 8, 10, 16, 17, 36, UINT_MAX };
    static const size_t maxes[] = { 0, 1, 2, 3, 7, 19, (size_t)INT_MAX, SIZE_MAX };
    static const unsigned long long inits[] = {
        0, 1, 15, (1ULL << 59) - 1, 1ULL << 59,
        (1ULL << 60) - 1, 1ULL << 60, 1ULL << 61, ULLONG_MAX
    };
    size_t i, j, k, l;

    for (i = 0; i < sizeof(inputs) / sizeof(inputs[0]); i++) {
        for (j = 0; j < sizeof(bases) / sizeof(bases[0]); j++) {
            for (k = 0; k < sizeof(maxes) / sizeof(maxes[0]); k++) {
                for (l = 0; l < sizeof(inits) / sizeof(inits[0]); l++) {
                    cur_input = inputs[i];
                    cur_base = bases[j];
                    cur_count = maxes[k];
                    cur_case = (int)l;
                    COMPARE_PARSE(inputs[i], bases[j], maxes[k], inits[l]);
                }
            }
        }
    }
}

static void test_integer_matrix(void)
{
    static const char *signs[] = { "", "+", "-" };
    static const char *prefixes[] = { "", "0", "0x", "0X", "00" };
    static const char *bodies[] = {
        "", "0", "1", "2", "7", "8", "9", "10", "15", "16",
        "ff", "FF", "100", "ffff", "10000", "deadBEEF",
        "7f", "80", "7fff", "8000", "7fffffff", "80000000",
        "127", "128", "129", "255", "256", "32767", "32768", "32769", "65535", "65536",
        "2147483647", "2147483648", "2147483649",
        "4294967295", "4294967296", "4294967297",
        "ffffffff", "100000000",
        "9223372036854775807", "9223372036854775808", "9223372036854775809",
        "7fffffffffffffff", "8000000000000000", "ffffffffffffffff", "10000000000000000",
        "18446744073709551614", "18446744073709551615", "18446744073709551616",
        "18446744073709551617", "569202370375329612767",
        "7777777777777777777777", "10000000000000000000000",
        "10000000000000000000000000000000000000000000000000000000000000000"
    };
    static const char *suffixes[] = { "", "\n", "\n\n", "z", " ", "\n0" };
    static const unsigned int bases[] = { 0, 1, 2, 7, 8, 10, 16, 17, 36, UINT_MAX };
    size_t si, pi, bi, su, ba;
    char input[256];

    for (si = 0; si < sizeof(signs) / sizeof(signs[0]); si++) {
        for (pi = 0; pi < sizeof(prefixes) / sizeof(prefixes[0]); pi++) {
            for (bi = 0; bi < sizeof(bodies) / sizeof(bodies[0]); bi++) {
                for (su = 0; su < sizeof(suffixes) / sizeof(suffixes[0]); su++) {
                    snprintf(input, sizeof(input), "%s%s%s%s", signs[si], prefixes[pi],
                             bodies[bi], suffixes[su]);
                    for (ba = 0; ba < sizeof(bases) / sizeof(bases[0]); ba++) {
                        cur_input = input;
                        cur_base = bases[ba];
                        cur_case = (int)((si << 24) | (pi << 20) | (bi << 12) | (su << 8) | ba);
                        COMPARE_NUMERIC(kstrtoull, kstrtoull_oracle, unsigned long long, input, bases[ba]);
                        COMPARE_NUMERIC(kstrtoll, kstrtoll_oracle, long long, input, bases[ba]);
                        COMPARE_NUMERIC(_kstrtoul, _kstrtoul_oracle, unsigned long, input, bases[ba]);
                        COMPARE_NUMERIC(_kstrtol, _kstrtol_oracle, long, input, bases[ba]);
                        COMPARE_NUMERIC(kstrtouint, kstrtouint_oracle, unsigned int, input, bases[ba]);
                        COMPARE_NUMERIC(kstrtoint, kstrtoint_oracle, int, input, bases[ba]);
                        COMPARE_NUMERIC(kstrtou16, kstrtou16_oracle, uint16_t, input, bases[ba]);
                        COMPARE_NUMERIC(kstrtos16, kstrtos16_oracle, int16_t, input, bases[ba]);
                        COMPARE_NUMERIC(kstrtou8, kstrtou8_oracle, uint8_t, input, bases[ba]);
                        COMPARE_NUMERIC(kstrtos8, kstrtos8_oracle, int8_t, input, bases[ba]);
                    }
                }
            }
        }
    }

    /* Explicit malformed sign/space/high-byte classes outside the cartesian matrix. */
    {
        static const char *extra[] = {
            "++1", "+-1", "-+1", "--1", "+ 1", "- 1", " +1", " -1",
            "\t1", "1\t", "\x80", "\xff", "1\x80", "\x80" "1", "\n1", "1\v"
        };
        size_t i;
        for (i = 0; i < sizeof(extra) / sizeof(extra[0]); i++) {
            for (ba = 0; ba < sizeof(bases) / sizeof(bases[0]); ba++) {
                cur_input = extra[i];
                cur_base = bases[ba];
                cur_case = 0x1000 + (int)i;
                COMPARE_NUMERIC(kstrtoull, kstrtoull_oracle, unsigned long long, extra[i], bases[ba]);
                COMPARE_NUMERIC(kstrtoll, kstrtoll_oracle, long long, extra[i], bases[ba]);
                COMPARE_NUMERIC(kstrtouint, kstrtouint_oracle, unsigned int, extra[i], bases[ba]);
                COMPARE_NUMERIC(kstrtoint, kstrtoint_oracle, int, extra[i], bases[ba]);
            }
        }
    }
}

static void test_bool_matrix(void)
{
    static const char *inputs[] = {
        "", "e", "E", "y", "Y", "t", "T", "1", "d", "D", "n", "N",
        "f", "F", "0", "o", "O", "on", "oN", "On", "ON", "of", "oF",
        "Of", "OF", "off", "onn", "yes garbage", "no garbage", "truex",
        "falsex", "enabled", "disabled", "2", "-1", "+1", " x", "\x80",
        "\xff", "o\x80", "o\xff"
    };
    size_t i;

    cur_input = NULL;
    COMPARE_BOOL(NULL);
    for (i = 0; i < sizeof(inputs) / sizeof(inputs[0]); i++) {
        cur_input = inputs[i];
        cur_case = (int)i;
        COMPARE_BOOL(inputs[i]);
    }
}

static void test_dec64_matrix(void)
{
    static const char *inputs[] = {
        "", "\n", ".", "+", "-", "abc", " 1.5", "1.5 ",
        "0", "1", "42", "0.0", "0.000", "1.5", "1.234", "42.0",
        "123.", ".5", ".123", ".001", "1.2", "0.01", "0.1",
        "1.23456", "3.1415926535", "0.999999999", "1.99", "1.234",
        "1.5\n", "42\n", "+1.5", "+.5", "-1.5", "-.5", "-0.0",
        "1.000000000", "18446744073.709551615", "18446744073709.551615",
        "0.18446744073709551615", "0.00000000000000000001", "0.00000000000000000000001",
        "0.0000000000000000000012345", "0.00000000000000000000000000000000423",
        "1.99999999999999999999999999999999999",
        "18446744073710.551615", "99999999999999999999", "1.0", "0.2",
        "0.18446744073709551616", "9223372036.854775807", "-9223372036.854775808",
        "9223372036.854775808", "-9223372036.854775809",
        "0.009223372036854775807", "-0.009223372036854775808",
        "0.09223372036854775808", "-0.09223372036854775809",
        "1.2x", "-1.2x", "1\n0", "1.\n", "1.\n\n", "1..2", ".5x"
    };
    static const unsigned int scales[] = {
        0, 1, 2, 3, 6, 9, 19, 20, 21, 23, 34, UINT_MAX
    };
    size_t i, j;

    for (i = 0; i < sizeof(inputs) / sizeof(inputs[0]); i++) {
        for (j = 0; j < sizeof(scales) / sizeof(scales[0]); j++) {
            cur_input = inputs[i];
            cur_scale = scales[j];
            cur_case = (int)((i << 8) | j);
            COMPARE_DEC64(inputs[i], scales[j]);
        }
    }
}

static void fill_user_source(unsigned char *src, const char *input)
{
    size_t len = strlen(input) + 1;
    size_t i;

    memset(src, 0x5a, 160);
    memcpy(src, input, len);
    for (i = len; i < 160; i++)
        src[i] = (unsigned char)('A' + (i % 26));
}

static void test_from_user_matrix(void)
{
    static const char *inputs[] = {
        "", "0", "1\n", "on", "off", "y", "n", "+123", "-128",
        "0x10", "1junk", "18446744073709551615", "18446744073709551616",
        "-2147483648", "-2147483649", "4294967295", "4294967296",
        "123456789012345678901234567890123456789012345678901234567890123456789012345"
    };
    static const unsigned int bases[] = { 0, 2, 10, 16 };
    unsigned char src[160];
    size_t i, ci, mi, bi;

    for (i = 0; i < sizeof(inputs) / sizeof(inputs[0]); i++) {
        fill_user_source(src, inputs[i]);
        for (mi = 0; mi < 3; mi++) {
            copy_mode = (int)mi;
            for (bi = 0; bi < sizeof(bases) / sizeof(bases[0]); bi++) {
                static const size_t small_counts[] = { 0, 1, 9, 10, 11, SIZE_MAX };
                static const size_t mid_counts[] = { 0, 1, 17, 18, 19, SIZE_MAX };
                static const size_t int_counts[] = { 0, 1, 33, 34, 35, SIZE_MAX };
                static const size_t long_counts[] = { 0, 1, 65, 66, 67, SIZE_MAX };
                const size_t *counts;
                size_t ncounts = sizeof(long_counts) / sizeof(long_counts[0]);

                cur_input = inputs[i];
                cur_base = bases[bi];
                cur_case = (int)((i << 12) | (mi << 8) | (bi << 4));

                counts = long_counts;
                for (ci = 0; ci < ncounts; ci++) {
                    cur_count = counts[ci];
                    COMPARE_FROM_USER(kstrtoull_from_user, kstrtoull_from_user_oracle,
                                      unsigned long long, src, counts[ci], bases[bi]);
                    COMPARE_FROM_USER(kstrtoll_from_user, kstrtoll_from_user_oracle,
                                      long long, src, counts[ci], bases[bi]);
                    COMPARE_FROM_USER(kstrtoul_from_user, kstrtoul_from_user_oracle,
                                      unsigned long, src, counts[ci], bases[bi]);
                    COMPARE_FROM_USER(kstrtol_from_user, kstrtol_from_user_oracle,
                                      long, src, counts[ci], bases[bi]);
                }
                counts = int_counts;
                for (ci = 0; ci < ncounts; ci++) {
                    cur_count = counts[ci];
                    COMPARE_FROM_USER(kstrtouint_from_user, kstrtouint_from_user_oracle,
                                      unsigned int, src, counts[ci], bases[bi]);
                    COMPARE_FROM_USER(kstrtoint_from_user, kstrtoint_from_user_oracle,
                                      int, src, counts[ci], bases[bi]);
                }
                counts = mid_counts;
                for (ci = 0; ci < ncounts; ci++) {
                    cur_count = counts[ci];
                    COMPARE_FROM_USER(kstrtou16_from_user, kstrtou16_from_user_oracle,
                                      uint16_t, src, counts[ci], bases[bi]);
                    COMPARE_FROM_USER(kstrtos16_from_user, kstrtos16_from_user_oracle,
                                      int16_t, src, counts[ci], bases[bi]);
                }
                counts = small_counts;
                for (ci = 0; ci < ncounts; ci++) {
                    cur_count = counts[ci];
                    COMPARE_FROM_USER(kstrtou8_from_user, kstrtou8_from_user_oracle,
                                      uint8_t, src, counts[ci], bases[bi]);
                    COMPARE_FROM_USER(kstrtos8_from_user, kstrtos8_from_user_oracle,
                                      int8_t, src, counts[ci], bases[bi]);
                }
            }

            /* Boolean has no base argument and a four-byte bounded buffer. */
            {
                static const size_t bool_counts[] = { 0, 1, 2, 3, 4, SIZE_MAX };
                for (ci = 0; ci < sizeof(bool_counts) / sizeof(bool_counts[0]); ci++) {
                    bool oval, rval;
                    int orv, rrv;
                    cur_input = inputs[i];
                    cur_count = bool_counts[ci];
                    cur_case = (int)(0x200000 + (i << 8) + (mi << 4) + ci);
                    memset(&oval, 0xa5, sizeof(oval));
                    memset(&rval, 0xa5, sizeof(rval));
                    EVENTS_ORACLE_CALL(orv = kstrtobool_from_user_oracle((const char *)src,
                                                                           bool_counts[ci], &oval));
                    rrv = kstrtobool_from_user((const char *)src, bool_counts[ci], &rval);
                    check_u64("bool-from-user return", (uint32_t)orv, (uint32_t)rrv);
                    check_bytes("bool-from-user result", &oval, &rval, sizeof(oval));
                    check_events("bool-from-user copy events");
                }
            }
        }
    }
}

int main(void)
{
    test_radix_matrix();
    test_parse_limit_matrix();
    test_integer_matrix();
    test_bool_matrix();
    test_dec64_matrix();
    test_from_user_matrix();

    printf("kstrtox differential: checks=%llu failures=%llu\n", checks, failures);
    return failures ? 1 : 0;
}
