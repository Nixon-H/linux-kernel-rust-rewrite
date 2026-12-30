// SPDX-License-Identifier: GPL-2.0
/* Host differential harness for Linux lib/cmdline.c oracle vs genuine Rust.
 * Validation-only; not part of the kernel build.  Oracle public symbols are
 * renamed before co-linking so both exact object implementations execute.
 */
#define _GNU_SOURCE
#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include <limits.h>
#include <stdbool.h>

#define MAX_EVENTS 512
#define OUT_INTS 32
#define NEXT_BUF_LEN 256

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
static const char *cur_option;
static int cur_nints;
static int cur_case;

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
    if (failures < 80) {
        fprintf(stderr,
                "FAIL %s: oracle=%llu rust=%llu input='%s' option='%s' nints=%d case=%d\n",
                what, a, b, cur_input ? cur_input : "<null>",
                cur_option ? cur_option : "<null>", cur_nints, cur_case);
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
        size_t i;
        unsigned long long av = 0, bv = 0;
        for (i = 0; i < len; i++) {
            if (((const unsigned char *)a)[i] != ((const unsigned char *)b)[i]) {
                av = i;
                bv = ((const unsigned char *)a)[i] * 256ULL + ((const unsigned char *)b)[i];
                break;
            }
        }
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

/* parse_option_str is a special instrumentation case.  Both the oracle GCC
 * object and the genuine Rust LLVM object retain the same strlen/strncmp
 * extern boundary, but LLVM hoists the loop-invariant strlen(option) out of
 * the token loop while the -Os GCC oracle repeats it once per token.  strlen
 * is pure in the kernel implementation, so that is a compiler representation
 * divergence rather than a semantic interaction difference.  Normalize repeat
 * strlen events after verifying that every repeated call has the same length;
 * all strncmp ordering and argument evidence remains exact.
 */
static size_t normalize_strlen_events(const struct event *src, size_t n,
                                      struct event *dst, int *bad)
{
    size_t i, out = 0;
    int seen = 0;
    uint64_t first_len = 0;

    for (i = 0; i < n; i++) {
        if (src[i].kind == 4) {
            if (!seen) {
                seen = 1;
                first_len = src[i].a;
                dst[out++] = src[i];
            } else if (src[i].a != first_len || src[i].b != 0 || src[i].c != 0) {
                *bad = 1;
            }
        } else {
            dst[out++] = src[i];
        }
    }
    return out;
}

static void check_events_parse_option(void)
{
    struct event onorm[MAX_EVENTS], rnorm[MAX_EVENTS];
    size_t on, rn, i;
    int bad = 0;

    checks++;
    on = normalize_strlen_events(oracle_events,
                                 oracle_nevents > MAX_EVENTS ? MAX_EVENTS : oracle_nevents,
                                 onorm, &bad);
    rn = normalize_strlen_events(events,
                                 nevents > MAX_EVENTS ? MAX_EVENTS : nevents,
                                 rnorm, &bad);
    if (bad || event_overflow != oracle_event_overflow || on != rn) {
        fail_values("parse_option normalized extern events", on, rn);
        return;
    }
    for (i = 0; i < on; i++) {
        if (onorm[i].kind != rnorm[i].kind ||
            onorm[i].a != rnorm[i].a ||
            onorm[i].b != rnorm[i].b ||
            onorm[i].c != rnorm[i].c) {
            fail_values("parse_option normalized extern events", i,
                        (uint64_t)rnorm[i].kind);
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

static int kernel_isxdigit(unsigned char c)
{
    return (_ctype[c] & (_D | _X)) != 0;
}

static unsigned int kernel_tolower_fast(unsigned int c)
{
    return c | 0x20;
}

/* Host copy of the upstream simple_strntoull digit-scanning algorithm. */
static unsigned int host_parse_integer(const char *s, unsigned int base,
                                       unsigned long long *p, size_t max_chars)
{
    unsigned long long res = 0;
    unsigned int rv = 0;

    while (rv < max_chars) {
        unsigned int c = (unsigned char)*s;
        unsigned int lc = kernel_tolower_fast(c);
        unsigned int val;

        if (c >= '0' && c <= '9')
            val = c - '0';
        else if (lc >= 'a' && lc <= 'f')
            val = lc - 'a' + 10;
        else
            break;
        if (val >= base)
            break;
        if (res & (~0ULL << 60)) {
            if (__builtin_mul_overflow(res, base, &res) ||
                __builtin_add_overflow(res, val, &res))
                res = ULLONG_MAX;
        } else {
            res = res * base + val;
        }
        rv++;
        s++;
    }
    *p = res;
    return rv;
}

static const char *host_fixup_radix(const char *s, unsigned int *base)
{
    if (*base == 0) {
        if (*s == '0') {
            if (kernel_tolower_fast((unsigned char)s[1]) == 'x' &&
                kernel_isxdigit((unsigned char)s[2]))
                *base = 16;
            else
                *base = 8;
        } else {
            *base = 10;
        }
    }
    if (*base == 16 && *s == '0' &&
        kernel_tolower_fast((unsigned char)s[1]) == 'x')
        return s + 2;
    return s;
}

static unsigned long long host_simple_strntoull(const char *startp, char **endp,
                                                unsigned int base, size_t max_chars)
{
    const char *cp;
    unsigned long long result = 0;
    size_t prefix_chars;
    unsigned int rv;

    cp = host_fixup_radix(startp, &base);
    prefix_chars = (size_t)(cp - startp);
    if (prefix_chars < max_chars) {
        rv = host_parse_integer(cp, base, &result, max_chars - prefix_chars);
        cp += rv;
    } else {
        cp = startp + max_chars;
    }
    if (endp)
        *endp = (char *)cp;
    return result;
}

unsigned long long simple_strtoull(const char *cp, char **endp, unsigned int base)
{
    const char *start = cp;
    char *end = NULL;
    unsigned long long ret = host_simple_strntoull(cp, &end, base, INT_MAX);

    if (endp)
        *endp = end;
    event_log(1, base, ret, end ? (uint64_t)(end - start) : UINT64_MAX);
    return ret;
}

long simple_strtol(const char *cp, char **endp, unsigned int base)
{
    long ret;

    if (*cp == '-')
        ret = (long)(0UL - (unsigned long)host_simple_strntoull(cp + 1, endp, base, INT_MAX));
    else
        ret = (long)host_simple_strntoull(cp, endp, base, INT_MAX);
    event_log(2, base, (uint64_t)ret, 0);
    return ret;
}

char *skip_spaces(const char *str)
{
    const char *start = str;

    while (_ctype[(unsigned char)*str] & _S)
        str++;
    event_log(3, (uint64_t)(str - start), 0, 0);
    return (char *)str;
}

size_t strlen(const char *s)
{
    size_t len = 0;

    while (s[len])
        len++;
    event_log(4, len, 0, 0);
    return len;
}

int strncmp(const char *a, const char *b, size_t n)
{
    size_t i;
    int ret = 0;

    for (i = 0; i < n; i++) {
        unsigned char ca = (unsigned char)a[i];
        unsigned char cb = (unsigned char)b[i];
        if (ca != cb || ca == 0 || cb == 0) {
            ret = (int)ca - (int)cb;
            break;
        }
    }
    event_log(5, n, (uint64_t)(int64_t)ret, 0);
    return ret;
}

/* Oracle-renamed implementation entry points. */
int get_option_oracle(char **, int *);
char *get_options_oracle(const char *, int, int *);
unsigned long long memparse_oracle(const char *, char **);
bool parse_option_str_oracle(const char *, const char *);
char *next_arg_oracle(char *, char **, char **);

/* Genuine Rust implementation entry points. */
int get_option(char **, int *);
char *get_options(const char *, int, int *);
unsigned long long memparse(const char *, char **);
bool parse_option_str(const char *, const char *);
char *next_arg(char *, char **, char **);

#define EVENTS_ORACLE_CALL(expr) \
    do { \
        events_reset(); \
        expr; \
        events_capture_oracle(); \
        events_reset(); \
    } while (0)

static uint64_t pointer_offset(const char *ptr, const char *base)
{
    if (!ptr)
        return UINT64_MAX;
    return (uint64_t)(ptr - base);
}

#define COMPARE_GET_OPTION(input, use_pint) \
    do { \
        const char *input_base = (input); \
        char *ocur = (char *)input_base; \
        char *rcur = (char *)input_base; \
        int oval, rval, orv, rrv; \
        memset(&oval, 0xa5, sizeof(oval)); \
        memset(&rval, 0xa5, sizeof(rval)); \
        EVENTS_ORACLE_CALL(orv = get_option_oracle(&ocur, (use_pint) ? &oval : NULL)); \
        rrv = get_option(&rcur, (use_pint) ? &rval : NULL); \
        check_u64("get_option return", (uint32_t)orv, (uint32_t)rrv); \
        check_u64("get_option cursor", pointer_offset(ocur, input_base), \
                  pointer_offset(rcur, input_base)); \
        check_bytes("get_option result", &oval, &rval, sizeof(oval)); \
        check_events("get_option extern events"); \
    } while (0)

#define COMPARE_GET_OPTIONS(input, nints) \
    do { \
        int oints[OUT_INTS], rints[OUT_INTS]; \
        char *oret, *rret; \
        memset(oints, 0xa5, sizeof(oints)); \
        memset(rints, 0xa5, sizeof(rints)); \
        EVENTS_ORACLE_CALL(oret = get_options_oracle(input, nints, oints)); \
        rret = get_options(input, nints, rints); \
        check_u64("get_options end pointer", pointer_offset(oret, input), \
                  pointer_offset(rret, input)); \
        check_bytes("get_options array", oints, rints, sizeof(oints)); \
        check_events("get_options extern events"); \
    } while (0)

#define COMPARE_MEMPARSE(input, use_retptr) \
    do { \
        char *oend = (char *)(uintptr_t)0x1111; \
        char *rend = (char *)(uintptr_t)0x1111; \
        unsigned long long oval, rval; \
        EVENTS_ORACLE_CALL(oval = memparse_oracle(input, (use_retptr) ? &oend : NULL)); \
        rval = memparse(input, (use_retptr) ? &rend : NULL); \
        check_u64("memparse value", oval, rval); \
        check_u64("memparse end pointer", pointer_offset(oend, input), \
                  pointer_offset(rend, input)); \
        check_events("memparse extern events"); \
    } while (0)

#define COMPARE_PARSE_OPTION(input, option) \
    do { \
        bool oval, rval; \
        EVENTS_ORACLE_CALL(oval = parse_option_str_oracle(input, option)); \
        rval = parse_option_str(input, option); \
        check_u64("parse_option_str return", oval ? 1 : 0, rval ? 1 : 0); \
        check_events_parse_option(); \
    } while (0)

static void test_get_option_matrix(void)
{
    static const char *inputs[] = {
        "", "0", "1", "123", "-1", "-", "+1", "--1", "-+1", "+-1",
        "0x10", "0X10", "010", "08", "123,456", "123-", "123-456",
        "-123-456", "-123-", "123 ", "123\t", "123x", ",", "-,", "-,5",
        " 123", "\t123", "2147483647", "2147483648", "2147483649",
        "-2147483647", "-2147483648", "-2147483649", "4294967295",
        "4294967296", "18446744073709551615", "18446744073709551616",
        "0x7fffffff", "0x80000000", "0xffffffff", "0x100000000",
        "0xffffffffffffffff", "0x10000000000000000", "\x80", "1\x80",
        "1\x80" ",2", "\xff" "9"
    };
    size_t i;

    for (i = 0; i < sizeof(inputs) / sizeof(inputs[0]); i++) {
        cur_input = inputs[i];
        cur_case = (int)i;
        COMPARE_GET_OPTION(inputs[i], 1);
        cur_case = 0x1000 + (int)i;
        COMPARE_GET_OPTION(inputs[i], 0);
    }

    /* Null cursor value in an otherwise valid cursor slot. */
    cur_input = NULL;
    cur_case = 0x2000;
    COMPARE_GET_OPTION(NULL, 1);
}

static void test_get_options_matrix(void)
{
    static const char *inputs[] = {
        "", "0", "1", "1,2,3", "1,2,3,", ",1,2", "1,,2", "1,",
        "1-4", "1-1", "1-0", "4-1", "0-0", "0-1", "0-2", "1-2,5,7-9",
        "1-4,6,8-10", "-1-3", "1--3", "-3--1", "0x1-0x4", "01-04",
        "08-10", "1-", "-", "-,", "abc", "1,x", "1,2x,3", "1 ,2",
        "1\t,2", "2147483645-2147483647", "2147483646-2147483647",
        "2147483647-2147483647", "-2147483648--2147483647",
        "-2147483648-2147483647", "2147483647--2147483648",
        "2147483646-2147483647,0", "4294967295-4294967296",
        "0-4294967295", "0-4294967296", "0-2147483648", "1-2147483647",
        "2-2147483647", "1-2147483648", "1-999999999999999999999",
        "18446744073709551615", "18446744073709551616,1", "\x80", "1\x80,2"
    };
    static const int counts[] = { -1, 0, 1, 2, 3, 4, 8, 16 };
    size_t i, j;

    for (i = 0; i < sizeof(inputs) / sizeof(inputs[0]); i++) {
        for (j = 0; j < sizeof(counts) / sizeof(counts[0]); j++) {
            cur_input = inputs[i];
            cur_nints = counts[j];
            cur_case = (int)((i << 4) | j);
            COMPARE_GET_OPTIONS(inputs[i], counts[j]);
        }
    }
}

static void test_memparse_matrix(void)
{
    static const char *plain_inputs[] = {
        "", "0", "1", "2", "3", "1023", "1024", "4095", "4096",
        "0x10", "010", "+1", "-1", "abc", "K", "1x", "1Kx", "1KK",
        "18446744073709551615", "18446744073709551616",
        "9223372036854775807", "9223372036854775808"
    };
    static const char suffixes[] = { 0, 'K', 'k', 'M', 'm', 'G', 'g', 'T', 't', 'P', 'p', 'E', 'e', 'x' };
    size_t i, j;
    char input[160];

    for (i = 0; i < sizeof(plain_inputs) / sizeof(plain_inputs[0]); i++) {
        for (j = 0; j < sizeof(suffixes) / sizeof(suffixes[0]); j++) {
            if (suffixes[j])
                snprintf(input, sizeof(input), "%s%c", plain_inputs[i], suffixes[j]);
            else
                snprintf(input, sizeof(input), "%s", plain_inputs[i]);
            cur_input = input;
            cur_case = (int)((i << 4) | j);
            COMPARE_MEMPARSE(input, 1);
            cur_case = 0x10000 + (int)((i << 4) | j);
            COMPARE_MEMPARSE(input, 0);
        }
    }

    /* Exact shift-overflow neighborhoods for every supported suffix width. */
    {
        static const struct { char suffix; unsigned int shift; } widths[] = {
            { 'K', 10 }, { 'M', 20 }, { 'G', 30 }, { 'T', 40 }, { 'P', 50 }, { 'E', 60 }
        };
        size_t w;
        for (w = 0; w < sizeof(widths) / sizeof(widths[0]); w++) {
            unsigned long long boundary = ULLONG_MAX >> widths[w].shift;
            long long delta;
            for (delta = -2; delta <= 2; delta++) {
                unsigned long long value = boundary + (unsigned long long)delta;
                snprintf(input, sizeof(input), "%llu%c", value, widths[w].suffix);
                cur_input = input;
                cur_case = 0x20000 + (int)(w * 8 + delta + 2);
                COMPARE_MEMPARSE(input, 1);
            }
            snprintf(input, sizeof(input), "%llu%c", ULLONG_MAX, widths[w].suffix);
            cur_input = input;
            cur_case = 0x21000 + (int)w;
            COMPARE_MEMPARSE(input, 1);
        }
    }
}

static void test_parse_option_matrix(void)
{
    static const char *inputs[] = {
        "", "foo", "foo,bar", "bar,foo", "bar,foo,baz", "foobar",
        "xfoo", "fooX", "foo=1", "foo=1,bar", "a=foo,b", "a,b=foo",
        ",foo", "foo,", ",foo,", "foo,,bar", "bar,,foo", "f,foo",
        "fo,foo", "foo,foo", "\x80" "foo", "foo\x80", "foo" "\x80" ",bar"
    };
    static const char *options[] = {
        "", "f", "fo", "foo", "foobar", "bar", "foo=1", "\x80" "foo", "foo\x80"
    };
    size_t i, j;

    for (i = 0; i < sizeof(inputs) / sizeof(inputs[0]); i++) {
        for (j = 0; j < sizeof(options) / sizeof(options[0]); j++) {
            cur_input = inputs[i];
            cur_option = options[j];
            cur_case = (int)((i << 4) | j);
            COMPARE_PARSE_OPTION(inputs[i], options[j]);
        }
    }
    cur_input = NULL;
    cur_option = "foo";
    cur_case = -1;
}

static void compare_next_step(char *obuf, char *rbuf, char **ocursor, char **rcursor,
                              int step)
{
    char *oparam = (char *)(uintptr_t)0x1111;
    char *rparam = (char *)(uintptr_t)0x1111;
    char *oval = (char *)(uintptr_t)0x2222;
    char *rval = (char *)(uintptr_t)0x2222;
    char *oret, *rret;

    cur_case = step;
    EVENTS_ORACLE_CALL(oret = next_arg_oracle(*ocursor, &oparam, &oval));
    rret = next_arg(*rcursor, &rparam, &rval);

    check_u64("next_arg return offset", pointer_offset(oret, obuf), pointer_offset(rret, rbuf));
    check_u64("next_arg param offset", pointer_offset(oparam, obuf), pointer_offset(rparam, rbuf));
    check_u64("next_arg val nullness", oval ? 0 : 1, rval ? 0 : 1);
    if (oval && rval)
        check_u64("next_arg val offset", pointer_offset(oval, obuf), pointer_offset(rval, rbuf));
    else
        checks++;
    check_events("next_arg extern events");

    *ocursor = oret;
    *rcursor = rret;
}

static void test_next_arg_matrix(void)
{
    static const char *inputs[] = {
        "", " ", "\t", "  ", "abc", "abc def", "abc  def", "abc\tdef",
        "abc=def", "abc=", "=def", "=", "a=b=c", "a==b", "a=b def",
        "\"abc\"", "\"abc def\"", "\"abc def\" next", "\"abc def\"   next",
        "\"abc", "\"abc ", "\"abc\"def", "\"abc\"def next", "\"\"",
        "\"\" next", "\"\"=x", "\"a\"=b", "\"a b\"=c d",
        "abc=\"def\"", "abc=\"def ghi\" next", "abc=\"def ghi\"", "abc=\"\"",
        "abc=\"\" next", "abc=\"def", "abc=\"def next", "abc=def\"",
        "abc=de\"f", "abc=\"de\"f\" next", "abc=\"de\"f\"",
        "\"a=b\"=c d", "\"a=b\" c", "a=\"b=c\" d", "a=b\"c\" d",
        "foo-bar_baz=1 next", "foo_bar-baz=2 next", "foo,bar baz",
        "a=1,2 b", "a=1,,2 b", "a b c", "a  b  c", " a", "\ta", "\na",
        "a\nb", "a\vb", "a\fb", "a\rb", "a\xa0" "b", "\x80" "a b",
        "a\x80" " b", "a=\x80" " b", "a=\"\x80\" b",
        "abc def=ghi", "abc=def ghi=jkl", "abc=def  ghi",
        "abc\x1f" "def", "abc\x7f" "def", "\"a\xa0" "b\" c", "a\xa0" "=b c"
    };
    size_t i;

    for (i = 0; i < sizeof(inputs) / sizeof(inputs[0]); i++) {
        char obuf[NEXT_BUF_LEN], rbuf[NEXT_BUF_LEN];
        char *ocur, *rcur;
        int step;

        memset(obuf, 0xa5, sizeof(obuf));
        memset(rbuf, 0xa5, sizeof(rbuf));
        for (size_t ci = 0;; ci++) {
            obuf[ci] = inputs[i][ci];
            rbuf[ci] = inputs[i][ci];
            if (!inputs[i][ci])
                break;
        }
        ocur = obuf;
        rcur = rbuf;
        cur_input = inputs[i];
        cur_option = NULL;
        cur_nints = 0;

        for (step = 0; step < 8; step++) {
            compare_next_step(obuf, rbuf, &ocur, &rcur, step);
            if (!*ocur && !*rcur)
                break;
            if (!*ocur || !*rcur) {
                check_u64("next_arg chain termination mismatch", *ocur, *rcur);
                break;
            }
        }
        check_bytes("next_arg final mutated buffer", obuf, rbuf, sizeof(obuf));
    }
}

static size_t symbol_count(size_t base, size_t len)
{
    size_t n = 1, i;
    for (i = 0; i < len; i++)
        n *= base;
    return n;
}

static void encode_symbols(char *out, const char *symbols, size_t base,
                           size_t len, size_t index)
{
    size_t pos;
    for (pos = 0; pos < len; pos++) {
        out[pos] = symbols[index % base];
        index /= base;
    }
    out[len] = 0;
}

static void test_get_option_exhaustive(void)
{
    static const char symbols[] = { '0', '1', '-', ',', 'x', ' ' };
    char input[8];
    size_t len, idx, total;

    /* Exhaustive short forms over sign/range/comma/radix/space punctuation. */
    for (len = 0; len <= 5; len++) {
        total = symbol_count(sizeof(symbols), len);
        for (idx = 0; idx < total; idx++) {
            encode_symbols(input, symbols, sizeof(symbols), len, idx);
            cur_input = input;
            cur_case = 0x30000 + (int)((len << 16) + idx);
            COMPARE_GET_OPTION(input, 1);
            cur_case = 0x38000 + (int)((len << 16) + idx);
            COMPARE_GET_OPTION(input, 0);
        }
    }
}

static void test_get_options_exhaustive(void)
{
    static const char symbols[] = { '0', '1', '2', '-', ',', 'x' };
    static const int counts[] = { -1, 0, 1, 2, 4, 8 };
    char input[8];
    size_t len, idx, total;
    size_t ci;

    /* Exhaustive short list/range grammars crossed with boundary capacities. */
    for (len = 0; len <= 4; len++) {
        total = symbol_count(sizeof(symbols), len);
        for (idx = 0; idx < total; idx++) {
            encode_symbols(input, symbols, sizeof(symbols), len, idx);
            for (ci = 0; ci < sizeof(counts) / sizeof(counts[0]); ci++) {
                cur_input = input;
                cur_nints = counts[ci];
                cur_case = 0x40000 + (int)((len << 20) + (idx << 4) + ci);
                COMPARE_GET_OPTIONS(input, counts[ci]);
            }
        }
    }
}

static void test_memparse_exhaustive(void)
{
    static const char symbols[] = { '0', '1', 'x', 'K', 'M', '-', '+' };
    char input[8];
    size_t len, idx, total;

    /* Exhaustive short digit/radix/sign/suffix combinations. */
    for (len = 0; len <= 4; len++) {
        total = symbol_count(sizeof(symbols), len);
        for (idx = 0; idx < total; idx++) {
            encode_symbols(input, symbols, sizeof(symbols), len, idx);
            cur_input = input;
            cur_case = 0x50000 + (int)((len << 16) + idx);
            COMPARE_MEMPARSE(input, 1);
            cur_case = 0x58000 + (int)((len << 16) + idx);
            COMPARE_MEMPARSE(input, 0);
        }
    }
}

static void test_parse_option_exhaustive(void)
{
    static const char symbols[] = { 'a', 'b', '=', ',', (char)0x80 };
    char input[8], option[4];
    size_t ilen, iidx, itotal, olen, oidx, ototal;

    /* Cross every short comma/equals/high-byte list with every short option. */
    for (ilen = 0; ilen <= 4; ilen++) {
        itotal = symbol_count(sizeof(symbols), ilen);
        for (iidx = 0; iidx < itotal; iidx++) {
            encode_symbols(input, symbols, sizeof(symbols), ilen, iidx);
            for (olen = 0; olen <= 2; olen++) {
                ototal = symbol_count(sizeof(symbols), olen);
                for (oidx = 0; oidx < ototal; oidx++) {
                    encode_symbols(option, symbols, sizeof(symbols), olen, oidx);
                    cur_input = input;
                    cur_option = option;
                    cur_case = 0x60000 + (int)((ilen << 22) + (iidx << 8) +
                                                 (olen << 4) + oidx);
                    COMPARE_PARSE_OPTION(input, option);
                }
            }
        }
    }
}

static void test_next_arg_exhaustive(void)
{
    static const char symbols[] = { 'a', 'b', ' ', '\t', '"', '=' };
    char input[8];
    size_t len, idx, total;

    /* Exhaustive short quote/space/equals state-machine inputs, including
     * unterminated quotes and leading delimiters, with chained tokenization.
     */
    for (len = 0; len <= 5; len++) {
        total = symbol_count(sizeof(symbols), len);
        for (idx = 0; idx < total; idx++) {
            char obuf[NEXT_BUF_LEN], rbuf[NEXT_BUF_LEN];
            char *ocur, *rcur;
            int step;

            encode_symbols(input, symbols, sizeof(symbols), len, idx);
            memset(obuf, 0xa5, sizeof(obuf));
            memset(rbuf, 0xa5, sizeof(rbuf));
            memcpy(obuf, input, len + 1);
            memcpy(rbuf, input, len + 1);
            ocur = obuf;
            rcur = rbuf;
            cur_input = input;
            cur_option = NULL;
            cur_nints = 0;
            for (step = 0; step < 5; step++) {
                compare_next_step(obuf, rbuf, &ocur, &rcur, step);
                if (!*ocur && !*rcur)
                    break;
                if (!*ocur || !*rcur) {
                    check_u64("next_arg exhaustive chain termination mismatch", *ocur, *rcur);
                    break;
                }
            }
            cur_case = 0x70000 + (int)((len << 16) + idx);
            check_bytes("next_arg exhaustive final mutated buffer", obuf, rbuf, sizeof(obuf));
        }
    }
}

int main(void)
{
    test_get_option_matrix();
    test_get_options_matrix();
    test_memparse_matrix();
    test_parse_option_matrix();
    test_next_arg_matrix();
    test_get_option_exhaustive();
    test_get_options_exhaustive();
    test_memparse_exhaustive();
    test_parse_option_exhaustive();
    test_next_arg_exhaustive();

    printf("cmdline differential: checks=%llu failures=%llu\n", checks, failures);
    return failures ? 1 : 0;
}
