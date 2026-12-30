// SPDX-License-Identifier: GPL-2.0
/* Host differential harness for Linux lib/glob.c oracle vs genuine Rust.
 * Validation-only; not part of the kernel build.
 */
#define _GNU_SOURCE
#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include <stdbool.h>

static unsigned long long checks;
static unsigned long long failures;
static const char *cur_pattern;
static size_t cur_case;
static size_t cur_len;

static void fail_bool(const char *what, int oracle, int rust, const char *input)
{
    if (failures < 80) {
        fprintf(stderr,
                "FAIL %s: oracle=%d rust=%d pattern='%s' input='%s' len=%zu case=%zu\n",
                what, oracle, rust, cur_pattern ? cur_pattern : "<null>",
                input ? input : "<binary>", cur_len, cur_case);
    }
    failures++;
}

static void check_bool(const char *what, bool oracle, bool rust, const char *input)
{
    checks++;
    if ((oracle != 0) != (rust != 0))
        fail_bool(what, oracle, rust, input);
}

bool glob_match_oracle(const char *, const char *);
bool glob_match_len_oracle(const char *, const char *, size_t);
bool glob_match(const char *, const char *);
bool glob_match_len(const char *, const char *, size_t);

static void compare_pair(const char *pat, const char *str)
{
    bool o, r;

    cur_pattern = pat;
    o = glob_match_oracle(pat, str);
    r = glob_match(pat, str);
    check_bool("glob_match", o, r, str);
}

static void compare_len_pair(const char *pat, const unsigned char *bytes, size_t len)
{
    bool o, r;

    cur_pattern = pat;
    cur_len = len;
    o = glob_match_len_oracle(pat, (const char *)bytes, len);
    r = glob_match_len(pat, (const char *)bytes, len);
    check_bool("glob_match_len", o, r, (const char *)bytes);
}

static void test_curated_matrix(void)
{
    static const char *patterns[] = {
        "", "a", "abc", "?", "??", "???", "*", "**", "***", "*a", "a*",
        "*a*", "a*b", "a*b*c", "*aaaaa", "aaaaa*", "*a*a*a*", "a**b",
        "a?c", "?bc", "ab?", "a?*c", "*?a", "?*a", "a?*?z",
        "[a]", "[abc]", "[!abc]", "[^abc]", "[]a]", "[!]a]", "[a-z]",
        "[!a-z]", "[z-a]", "[a-a]", "[--0]", "[!a-z]x", "x[a-z]y",
        "[a-z][0-9]", "[a-]", "[-a]", "[a-b-c]", "[a--]", "[a-\\]",
        "[", "[]", "[!", "[a", "[a-", "[a-z", "[a-zx", "[\\]", "[\\a]",
        "\\", "\\\\", "\\a", "\\*", "\\?", "\\[", "\\]", "a\\", "a\\*",
        "a\\?b", "*\\*", "*\\?", "*\\[", "a/b", "*/a/b", ".hidden", "*.*",
        "*.c", "*.[ch]", "*.[!ch]", "foo[0-9]bar", "foo[!0-9]bar",
        "\x80", "\xff", "[\x80-\xff]", "[!\x80-\xff]", "\x80*", "?\x80",
        "a[a-z0-9]z", "a[!a-z0-9]z", "a[]x]z", "a[!]x]z", "*[a-z]*",
        "*[!a-z]*", "?*?*?", "*a*a*a*a*a*a*a*a*a*b"
    };
    static const char *strings[] = {
        "", "a", "b", "x", "z", "0", "5", "9", "abc", "abd", "ab", "abcd",
        "ac", "axc", "az", "azz", "aaaaa", "aaaaaaaaaa", "aaaaaaaaaab",
        "baaaaaaaaaa", "abbbc", "acbac", "foo.c", "foo.h", "foo.x", ".hidden",
        "hidden", "a/b", "x/a/b", "/a/b", "a//b", "foo5bar", "foo0bar",
        "foobar", "foo-bar", "xay", "xzy", "x0y", "a0z", "amz", "azz",
        "a z", "a-z", "*", "?", "[", "]", "\\", "\\*", "a*", "a?",
        "\x80", "\xff", "a\x80", "a\xff", "\x80" "z", "a\x80" "z",
        "\xa0", "a\xa0", "\xc3\xa9", "longertextailingpatterninput",
        "ababababababababababab", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaab"
    };
    size_t i, j;

    for (i = 0; i < sizeof(patterns) / sizeof(patterns[0]); i++) {
        for (j = 0; j < sizeof(strings) / sizeof(strings[0]); j++) {
            cur_case = (i << 16) | j;
            compare_pair(patterns[i], strings[j]);
        }
    }
}

static void test_generated_classes(void)
{
    static const unsigned char centers[] = {
        0x01, 0x20, 0x2d, 0x30, 0x39, 0x41, 0x5a, 0x5d,
        0x61, 0x7a, 0x7f, 0x80, 0xa0, 0xff
    };
    char pat[32];
    char input[2] = { 0, 0 };
    size_t lo, hi, invert, ci;

    for (lo = 0; lo < sizeof(centers); lo++) {
        for (hi = 0; hi < sizeof(centers); hi++) {
            for (invert = 0; invert < 2; invert++) {
                int n = 0;
                pat[n++] = '[';
                if (invert)
                    pat[n++] = '!';
                pat[n++] = (char)centers[lo];
                pat[n++] = '-';
                pat[n++] = (char)centers[hi];
                pat[n++] = ']';
                pat[n] = 0;
                for (ci = 0; ci < sizeof(centers); ci++) {
                    input[0] = (char)centers[ci];
                    cur_case = 0x1000000 + (lo << 16) + (hi << 8) + (invert << 4) + ci;
                    compare_pair(pat, input);
                }
            }
        }
    }
}

static void test_bounded_inputs(void)
{
    static const char *patterns[] = {
        "", "*", "?", "abc", "abc*", "a*c", "[a-c]bc", "[!a-c]bc",
        "\\*", "*\xff", "?????", "*tail", "a?c??"
    };
    static const unsigned char inputs[][32] = {
        {0},
        {'a',0},
        {'a','b','c',0},
        {'a','b','c','d',0},
        {'a',0,'c',0},
        {'a','b',0,'d',0},
        {'*',0},
        {'t','a','i','l',0},
        {'x','t','a','i','l',0},
        {0xff,0},
        {'a','x','c','d','e',0},
        {'a','b','c','d','e','f','g','h',0},
        {'a','b','c','d','e','f','g','h','i','j','k','l','m','n','o','p',0},
    };
    unsigned char bounded[32];
    size_t pi, ii, len;

    /* Copy each fixture into a fixed nonzero-padded non-terminated window.
     * Every len in 0..32 is valid readable storage; NUL bytes inside the
     * window exercise the upstream early-string-termination rule.
     */
    for (ii = 0; ii < sizeof(inputs) / sizeof(inputs[0]); ii++) {
        memset(bounded, 'Z', sizeof(bounded));
        memcpy(bounded, inputs[ii], sizeof(inputs[ii]));
        for (pi = 0; pi < sizeof(patterns) / sizeof(patterns[0]); pi++) {
            for (len = 0; len <= sizeof(bounded); len++) {
                cur_case = 0x2000000 + (ii << 16) + (pi << 8) + len;
                compare_len_pair(patterns[pi], bounded, len);
            }
        }
    }
}

static void test_backtracking_growth(void)
{
    char pat[96];
    char str[128];
    size_t a_count, tail, extra;

    /* Systematic one-star retry matrix, including the documented quadratic
     * worst-case shape and both successful and exhausting backtracking.
     */
    for (a_count = 0; a_count <= 16; a_count++) {
        for (tail = 0; tail <= 8; tail++) {
            size_t n = 0, i;
            pat[n++] = '*';
            for (i = 0; i < a_count; i++)
                pat[n++] = 'a';
            for (i = 0; i < tail; i++)
                pat[n++] = (char)('b' + (i % 3));
            pat[n] = 0;
            for (extra = 0; extra <= 24; extra++) {
                memset(str, 'a', sizeof(str));
                for (i = 0; i < extra && i + 1 < sizeof(str); i++)
                    str[i] = 'a';
                str[extra < sizeof(str) ? extra : sizeof(str) - 1] = 0;
                if (extra + 1 < sizeof(str))
                    str[extra] = extra % 5 == 4 ? 'b' : 'a';
                str[extra + 1 < sizeof(str) ? extra + 1 : sizeof(str) - 1] = 0;
                cur_case = 0x3000000 + (a_count << 16) + (tail << 8) + extra;
                compare_pair(pat, str);
            }
        }
    }
}

static void test_exhaustive_microgrammar(void)
{
    static const char patsymbols[] = { 'a', '*', '?', '[', ']', '!', '-', '\\' };
    static const char strsymbols[] = { 'a', 'b', 'x', '0' };
    char pat[8];
    char str[8];
    size_t plen, slen;
    size_t ip, is;

    /* Exhaustive microgrammar over the metacharacter alphabet.  This covers
     * wildcard/backtrack ordering, malformed-class literal fallthrough,
     * complement/range punctuation positions, and terminal-backslash escapes
     * for every pattern length through four and input length through four.
     */
    for (plen = 0; plen <= 4; plen++) {
        size_t pcount = 1;
        for (ip = 0; ip < plen; ip++)
            pcount *= sizeof(patsymbols);
        for (ip = 0; ip < pcount; ip++) {
            size_t x = ip, pos;
            for (pos = 0; pos < plen; pos++) {
                pat[pos] = patsymbols[x % sizeof(patsymbols)];
                x /= sizeof(patsymbols);
            }
            pat[plen] = 0;
            for (slen = 0; slen <= 4; slen++) {
                size_t scount = 1;
                for (is = 0; is < slen; is++)
                    scount *= sizeof(strsymbols);
                for (is = 0; is < scount; is++) {
                    size_t y = is;
                    for (pos = 0; pos < slen; pos++) {
                        str[pos] = strsymbols[y % sizeof(strsymbols)];
                        y /= sizeof(strsymbols);
                    }
                    str[slen] = 0;
                    cur_case = 0x4000000 + (ip << 8) + (slen << 5) + is;
                    compare_pair(pat, str);
                }
            }
        }
    }
}

int main(void)
{
    test_curated_matrix();
    test_generated_classes();
    test_bounded_inputs();
    test_backtracking_growth();
    test_exhaustive_microgrammar();

    printf("glob differential: checks=%llu failures=%llu\n", checks, failures);
    return failures ? 1 : 0;
}
