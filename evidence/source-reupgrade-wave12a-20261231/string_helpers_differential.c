// Differential host harness: pristine Linux 7.3.7 lib/string_helpers.o
// versus the genuine source-level Rust port.  Validation-only tooling;
// neither the harness nor the renamed oracle participates in the kernel build.
//
// Both objects share deterministic allocation, ctype/hex, command-line,
// file-path, get_options, snprintf/kasprintf, and devres externs.  Oracle
// output state is snapshotted, the environment is reset, and the Rust run
// must reproduce it byte-for-byte.
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define ARRAY_SIZE(x) (sizeof(x) / sizeof((x)[0]))
#define ENOENT 2
#define ENOMEM 12
#define EINVAL 22
#define ENAMETOOLONG 36
#define GFP_KERNEL 0xcc0U
#define GFP_ZERO 0x100U
#define STRING_UNITS_10 0U
#define STRING_UNITS_2 1U
#define STRING_UNITS_NO_SPACE (1U << 30)
#define STRING_UNITS_NO_BYTES (1U << 31)
#define UNESCAPE_SPACE 1U
#define UNESCAPE_OCTAL 2U
#define UNESCAPE_HEX 4U
#define UNESCAPE_SPECIAL 8U
#define ESCAPE_SPACE 1U
#define ESCAPE_SPECIAL 2U
#define ESCAPE_NULL 4U
#define ESCAPE_OCTAL 8U
#define ESCAPE_NP 16U
#define ESCAPE_HEX 32U
#define ESCAPE_NA 64U
#define ESCAPE_NAP 128U
#define ESCAPE_APPEND 256U

// ---------------------------------------------------------------------------
// Kernel string/ctype/hex externs.
// ---------------------------------------------------------------------------

#define _U 0x01
#define _L 0x02
#define _D 0x04
#define _C 0x08
#define _P 0x10
#define _S 0x20
#define _X 0x40
#define _SP 0x80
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

const char hex_asc[] = "0123456789abcdef";

int hex_to_bin(unsigned char ch)
{
    if (ch >= '0' && ch <= '9')
        return ch - '0';
    if (ch >= 'a' && ch <= 'f')
        return ch - 'a' + 10;
    if (ch >= 'A' && ch <= 'F')
        return ch - 'A' + 10;
    return -1;
}

size_t strlen(const char *s)
{
    const char *p = s;
    while (*p)
        p++;
    return (size_t)(p - s);
}

int strcmp(const char *a, const char *b)
{
    while (*a && *a == *b) {
        a++;
        b++;
    }
    return (int)(unsigned char)*a - (int)(unsigned char)*b;
}

char *strchr(const char *s, int c)
{
    for (;;) {
        if ((unsigned char)*s == (unsigned char)c)
            return (char *)s;
        if (!*s)
            return (char *)0;
        s++;
    }
}

// ---------------------------------------------------------------------------
// Deterministic allocation and variadic formatting externs.
// ---------------------------------------------------------------------------

#define POOL_SIZE (512U * 1024U)
static unsigned char pool[POOL_SIZE] __attribute__((aligned(64)));
static unsigned char pool_snap[POOL_SIZE];
static size_t pool_pos;
static unsigned long alloc_calls;
static unsigned long free_calls;
static int alloc_fail_after = -1;

#define MAX_ALLOC_LOG 128
struct alloc_log_entry {
    size_t size;
    unsigned int flags;
    void *cache;
    int kind;
};
static struct alloc_log_entry alloc_log[MAX_ALLOC_LOG];
static unsigned int alloc_log_len;

// The actual cache objects need only be stable distinct addresses shared by
// both implementations.  Row zero/index 12 and 13 are the constant-size slab
// compositions used by this translation unit.
static unsigned long cache_objects[2][16];
void *kmalloc_caches[2][16];

static void log_alloc(size_t size, unsigned int flags, void *cache, int kind)
{
    if (alloc_log_len < MAX_ALLOC_LOG) {
        alloc_log[alloc_log_len].size = size;
        alloc_log[alloc_log_len].flags = flags;
        alloc_log[alloc_log_len].cache = cache;
        alloc_log[alloc_log_len].kind = kind;
    }
    alloc_log_len++;
}

static void *alloc_common(size_t size, unsigned int flags, void *cache, int kind)
{
    unsigned long call = ++alloc_calls;
    log_alloc(size, flags, cache, kind);
    if (alloc_fail_after >= 0 && (long)call > alloc_fail_after)
        return (void *)0;
    pool_pos = (pool_pos + 63U) & ~63UL;
    if (pool_pos + size + 64U > POOL_SIZE)
        return (void *)0;
    void *p = pool + pool_pos;
    pool_pos += (size + 63U) & ~63UL;
    memset(p, 0, size ? size : 1);
    return p;
}

void *__kmalloc_noprof(size_t size, unsigned int flags)
{
    return alloc_common(size, flags, (void *)0, 1);
}

void *__kmalloc_cache_noprof(void *cache, unsigned int flags, size_t size)
{
    return alloc_common(size, flags, cache, 2);
}

void kfree(const void *p)
{
    (void)p;
    free_calls++;
}

// Minimal deterministic formatter for the exact kernel-format families used
// by this translation unit (%u with optional zero width, %s, %zu, and literal
// text).  A host libc vsnprintf is unsuitable here because the kernel oracle
// deliberately calls variadic functions in the no-SSE kernel convention and
// does not initialize AL for the host SSE variadic prologue.  Integer/pointer
// va_arg extraction is unaffected and is all these formats require.
static void fmt_dec(char *buf, size_t size, size_t *written, unsigned long long v,
                    int width, int zero_pad)
{
    char tmp[24];
    int n = 0;
    do {
        tmp[n++] = (char)('0' + v % 10);
        v /= 10;
    } while (v && n < (int)sizeof(tmp));
    int pad = width - n;
    if (pad < 0)
        pad = 0;
    if (zero_pad) {
        while (pad-- > 0) {
            if (size && *written + 1 < size)
                buf[*written] = '0';
            (*written)++;
        }
    }
    while (n > 0) {
        if (size && *written + 1 < size)
            buf[*written] = tmp[--n];
        else
            n--;
        (*written)++;
    }
}

static int format_simple(char *buf, size_t size, const char *fmt, va_list ap)
{
    size_t written = 0;
    for (const char *p = fmt; *p; p++) {
        if (*p != '%') {
            if (size && written + 1 < size)
                buf[written] = *p;
            written++;
            continue;
        }
        p++;
        int zero_pad = 0;
        if (*p == '0') {
            zero_pad = 1;
            p++;
        }
        int width = 0;
        while (*p >= '0' && *p <= '9') {
            width = width * 10 + *p - '0';
            p++;
        }
        if (*p == 'u') {
            fmt_dec(buf, size, &written, va_arg(ap, unsigned int), width, zero_pad);
        } else if (*p == 'z' && p[1] == 'u') {
            p++;
            fmt_dec(buf, size, &written, va_arg(ap, size_t), width, zero_pad);
        } else if (*p == 's') {
            const char *x = va_arg(ap, const char *);
            while (*x) {
                if (size && written + 1 < size)
                    buf[written] = *x;
                written++;
                x++;
            }
        } else if (*p == '%') {
            if (size && written + 1 < size)
                buf[written] = '%';
            written++;
        }
    }
    if (size) {
        size_t end = written < size ? written : size - 1;
        buf[end] = 0;
    }
    return (int)written;
}

int snprintf(char *buf, size_t size, const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    int ret = format_simple(buf, size, fmt, ap);
    va_end(ap);
    return ret;
}

char *kasprintf(unsigned int gfp, const char *fmt, ...)
{
    va_list ap, copy;
    va_start(ap, fmt);
    va_copy(copy, ap);
    int len = format_simple((char *)0, 0, fmt, ap);
    va_end(ap);
    if (len < 0) {
        va_end(copy);
        return (char *)0;
    }
    char *out = __kmalloc_noprof((size_t)len + 1, gfp);
    if (!out) {
        va_end(copy);
        return (char *)0;
    }
    format_simple(out, (size_t)len + 1, fmt, copy);
    va_end(copy);
    return out;
}

char *kstrdup(const char *s, unsigned int gfp)
{
    size_t n = strlen(s) + 1;
    char *p = __kmalloc_noprof(n, gfp);
    if (p)
        memcpy(p, s, n);
    return p;
}

void *memdup_user_nul(const void *src, size_t len)
{
    char *p = __kmalloc_noprof(len + 1, GFP_KERNEL);
    if (!p)
        return (void *)(long)-ENOMEM;
    memcpy(p, src, len);
    p[len] = 0;
    return p;
}

// ---------------------------------------------------------------------------
// Command-line parser/file-path/devres extern models.
// ---------------------------------------------------------------------------

static unsigned long parse_number(const char *s, const char **end)
{
    int neg = 0;
    if (*s == '-') {
        neg = 1;
        s++;
    }
    unsigned long v = strtoul(s, (char **)end, 0);
    if ((const char *)*end == s)
        *end = s;
    return neg ? 0UL - v : v;
}

// A compact deterministic get_options model.  It implements the count-first
// comma-list and positive-range behavior needed to exercise parse_int_array;
// both objects consume exactly the same model.
char *get_options(const char *str, int nints, int *ints)
{
    int validate = nints == 0;
    int i = 1;
    while (validate || i < nints) {
        const char *end;
        int first = (int)parse_number(str, &end);
        if (end == str)
            break;
        str = end;
        if (!validate)
            ints[i] = first;
        if (*str == '-') {
            const char *end2;
            int upper = (int)parse_number(str + 1, &end2);
            if (end2 != str + 1) {
                str = end2;
                int x;
                for (x = first; x < upper && (validate || i < nints); x++) {
                    if (!validate)
                        ints[i] = x;
                    i++;
                }
                if (!validate && i >= nints)
                    break;
                continue;
            }
        }
        i++;
        if (*str != ',')
            break;
        str++;
    }
    ints[0] = i - 1;
    return (char *)str;
}

static int cmdline_mode;
int get_cmdline(void *task, char *buffer, int buflen)
{
    (void)task;
    static const char embedded[] = {'c','m','d','\0','l','i','n','e','\0','x','\n','\0'};
    if (cmdline_mode == 1)
        return 0;
    int n = (int)sizeof(embedded);
    if (n > buflen)
        n = buflen;
    memcpy(buffer, embedded, (size_t)n);
    return n;
}

static int file_path_error;
char *file_path(void *file, char *buf, int len)
{
    (void)file;
    if (file_path_error)
        return (char *)(long)-ENAMETOOLONG;
    const char *path = "/fake/pa\tth\nend";
    int n = (int)strlen(path) + 1;
    if (n > len)
        n = len;
    memcpy(buf, path, (size_t)n);
    if (len > 0)
        buf[len - 1] = 0;
    return buf;
}

static unsigned long devres_alloc_calls;
static unsigned long devres_free_calls;
static unsigned long devres_add_calls;
static size_t devres_last_size;
static unsigned int devres_last_gfp;
static int devres_last_nid;
static int devres_last_release_present;
static char devres_last_name[96];
static void *devres_add_dev;
static void *devres_add_res;

void *__devres_alloc_node(void (*release)(void *, void *), size_t size,
                          unsigned int gfp, int nid, const char *name)
{
    devres_alloc_calls++;
    devres_last_size = size;
    devres_last_gfp = gfp;
    devres_last_nid = nid;
    devres_last_release_present = release != (void *)0;
    strncpy(devres_last_name, name ? name : "", sizeof(devres_last_name) - 1);
    return __kmalloc_noprof(size, gfp);
}

void devres_free(void *res)
{
    (void)res;
    devres_free_calls++;
}

void devres_add(void *dev, void *res)
{
    devres_add_calls++;
    devres_add_dev = dev;
    devres_add_res = res;
}

// ---------------------------------------------------------------------------
// Objects under test.
// ---------------------------------------------------------------------------

#define SH_API(prefix) \
    extern int prefix##string_get_size(uint64_t size, uint64_t blk_size, unsigned int units, char *buf, int len); \
    extern int prefix##parse_int_array(const char *buf, size_t count, int **array); \
    extern int prefix##parse_int_array_user(const char *from, size_t count, int **array); \
    extern int prefix##string_unescape(char *src, char *dst, size_t size, unsigned int flags); \
    extern int prefix##string_escape_mem(const char *src, size_t isz, char *dst, size_t osz, unsigned int flags, const char *only); \
    extern char *prefix##kstrdup_quotable(const char *src, unsigned int gfp); \
    extern char *prefix##kstrdup_quotable_cmdline(void *task, unsigned int gfp); \
    extern char *prefix##kstrdup_quotable_file(void *file, unsigned int gfp); \
    extern char *prefix##kstrdup_and_replace(const char *src, char old, char newc, unsigned int gfp); \
    extern char **prefix##kasprintf_strarray(unsigned int gfp, const char *prefix, size_t n); \
    extern void prefix##kfree_strarray(char **array, size_t n); \
    extern char **prefix##devm_kasprintf_strarray(void *dev, const char *prefix, size_t n); \
    extern char *prefix##skip_spaces(const char *str); \
    extern char *prefix##strim(char *str); \
    extern bool prefix##sysfs_streq(const char *s1, const char *s2); \
    extern int prefix##match_string(const char * const *array, size_t n, const char *string); \
    extern int prefix##__sysfs_match_string(const char * const *array, size_t n, const char *string); \
    extern char *prefix##strreplace(char *str, char old, char newc); \
    extern void prefix##memcpy_and_pad(void *dest, size_t dest_len, const void *src, size_t count, int pad)

SH_API();
SH_API(oracle_);

// ---------------------------------------------------------------------------
// Comparison and deterministic environment helpers.
// ---------------------------------------------------------------------------

static unsigned long long checks;
static unsigned long long failures;

static void check_int(const char *what, long long oracle, long long rust)
{
    checks++;
    if (oracle != rust) {
        failures++;
        if (failures < 80)
            printf("FAIL %s: oracle=%lld rust=%lld\n", what, oracle, rust);
    }
}

static void check_ptr(const char *what, const void *oracle, const void *rust)
{
    checks++;
    if (oracle != rust) {
        failures++;
        if (failures < 80)
            printf("FAIL %s: oracle=%p rust=%p\n", what, oracle, rust);
    }
}

static void check_mem(const char *what, const void *oracle, const void *rust, size_t n)
{
    checks++;
    if (memcmp(oracle, rust, n) != 0) {
        failures++;
        if (failures < 80) {
            const unsigned char *a = oracle, *b = rust;
            printf("FAIL %s: memory differs:", what);
            int shown = 0;
            for (size_t i = 0; i < n && shown < 10; i++)
                if (a[i] != b[i]) {
                    printf(" [%zu]%02x!=%02x", i, a[i], b[i]);
                    shown++;
                }
            printf("\n");
        }
    }
}

struct env_snapshot {
    size_t pool_pos;
    unsigned long alloc_calls;
    unsigned long free_calls;
    int alloc_fail_after;
    struct alloc_log_entry alloc_log[MAX_ALLOC_LOG];
    unsigned int alloc_log_len;
    unsigned long devres_alloc_calls;
    unsigned long devres_free_calls;
    unsigned long devres_add_calls;
    size_t devres_last_size;
    unsigned int devres_last_gfp;
    int devres_last_nid;
    int devres_last_release_present;
    char devres_last_name[96];
    void *devres_add_dev;
    void *devres_add_res;
};
static struct env_snapshot env_snap;

static void env_reset(void)
{
    memset(pool, 0, sizeof(pool));
    pool_pos = 0;
    alloc_calls = 0;
    free_calls = 0;
    alloc_fail_after = -1;
    memset(alloc_log, 0, sizeof(alloc_log));
    alloc_log_len = 0;
    cmdline_mode = 0;
    file_path_error = 0;
    devres_alloc_calls = 0;
    devres_free_calls = 0;
    devres_add_calls = 0;
    devres_last_size = 0;
    devres_last_gfp = 0;
    devres_last_nid = 0;
    devres_last_release_present = 0;
    memset(devres_last_name, 0, sizeof(devres_last_name));
    devres_add_dev = (void *)0;
    devres_add_res = (void *)0;
}

static void save_env(void)
{
    memcpy(pool_snap, pool, sizeof(pool));
    memset(&env_snap, 0, sizeof(env_snap));
    env_snap.pool_pos = pool_pos;
    env_snap.alloc_calls = alloc_calls;
    env_snap.free_calls = free_calls;
    env_snap.alloc_fail_after = alloc_fail_after;
    memcpy(env_snap.alloc_log, alloc_log, sizeof(alloc_log));
    env_snap.alloc_log_len = alloc_log_len;
    env_snap.devres_alloc_calls = devres_alloc_calls;
    env_snap.devres_free_calls = devres_free_calls;
    env_snap.devres_add_calls = devres_add_calls;
    env_snap.devres_last_size = devres_last_size;
    env_snap.devres_last_gfp = devres_last_gfp;
    env_snap.devres_last_nid = devres_last_nid;
    env_snap.devres_last_release_present = devres_last_release_present;
    memcpy(env_snap.devres_last_name, devres_last_name, sizeof(devres_last_name));
    env_snap.devres_add_dev = devres_add_dev;
    env_snap.devres_add_res = devres_add_res;
}

static void check_env(void)
{
    check_mem("allocation pool", pool_snap, pool, sizeof(pool));
    check_int("pool position", (long long)env_snap.pool_pos, (long long)pool_pos);
    check_int("allocation calls", (long long)env_snap.alloc_calls, (long long)alloc_calls);
    check_int("free calls", (long long)env_snap.free_calls, (long long)free_calls);
    check_mem("allocation log", env_snap.alloc_log, alloc_log, sizeof(alloc_log));
    check_int("allocation log length", env_snap.alloc_log_len, alloc_log_len);
    check_int("devres alloc calls", (long long)env_snap.devres_alloc_calls, (long long)devres_alloc_calls);
    check_int("devres free calls", (long long)env_snap.devres_free_calls, (long long)devres_free_calls);
    check_int("devres add calls", (long long)env_snap.devres_add_calls, (long long)devres_add_calls);
    check_int("devres size", (long long)env_snap.devres_last_size, (long long)devres_last_size);
    check_int("devres gfp", env_snap.devres_last_gfp, devres_last_gfp);
    check_int("devres nid", env_snap.devres_last_nid, devres_last_nid);
    check_int("devres release present", env_snap.devres_last_release_present, devres_last_release_present);
    check_mem("devres release name", env_snap.devres_last_name, devres_last_name, sizeof(devres_last_name));
    check_ptr("devres add dev", env_snap.devres_add_dev, devres_add_dev);
    check_ptr("devres add res", env_snap.devres_add_res, devres_add_res);
}

static void harness_init(void)
{
    for (size_t i = 0; i < 2; i++)
        for (size_t j = 0; j < 16; j++) {
            cache_objects[i][j] = 0x1000 + i * 16 + j;
            kmalloc_caches[i][j] = &cache_objects[i][j];
        }
}

// Shared caller-visible buffers, reused in both runs after copying oracle
// state so pointer-valued results are deterministic bit-for-bit.
static char buf_a[8192], buf_b[8192], buf_copy[8192];
static int ints_copy[64];
static const char test_input_bytes[] = {
    'A', 'b', ' ', '\n', '\r', '\t', '\v', '\f', '\a', 0x1b,
    '\\', '"', '\0', (char)0x80, (char)0xff, 'z', '0', 'x', 0
};

// string_get_size formatting across units, block sizes, significant-digit
// rounding boundaries, truncation lengths, and flag combinations.
static void test_string_get_size(void)
{
    static const uint64_t sizes[] = {0, 1, 999, 1000, 1024, 1536, 999499, 1000000,
                                     123456789, 0xffffffffULL, 0x100000000ULL,
                                     0xfffffffffffff000ULL};
    static const uint64_t blks[] = {1, 512, 4096, 0x100000000ULL};
    static const unsigned int unit_cases[] = {
        STRING_UNITS_10,
        STRING_UNITS_2,
        STRING_UNITS_10 | STRING_UNITS_NO_SPACE,
        STRING_UNITS_2 | STRING_UNITS_NO_BYTES,
        STRING_UNITS_2 | STRING_UNITS_NO_SPACE | STRING_UNITS_NO_BYTES,
    };
    static const int lens[] = {0, 1, 5, 9, 64};

    for (size_t si = 0; si < ARRAY_SIZE(sizes); si++) {
        for (size_t bi = 0; bi < ARRAY_SIZE(blks); bi++) {
            for (size_t ui = 0; ui < ARRAY_SIZE(unit_cases); ui++) {
                for (size_t li = 0; li < ARRAY_SIZE(lens); li++) {
                    env_reset();
                    memset(buf_a, 0xa5, sizeof(buf_a));
                    int ro = oracle_string_get_size(sizes[si], blks[bi], unit_cases[ui], buf_a, lens[li]);
                    memcpy(buf_copy, buf_a, sizeof(buf_a));
                    save_env();
                    env_reset();
                    memset(buf_a, 0xa5, sizeof(buf_a));
                    int rr = string_get_size(sizes[si], blks[bi], unit_cases[ui], buf_a, lens[li]);
                    check_int("string_get_size return", ro, rr);
                    check_mem("string_get_size buffer", buf_copy, buf_a, sizeof(buf_a));
                    check_env();
                }
            }
        }
    }
}

// Integer-array parsing, including empty input, comma lists, ranges,
// truncated user input, and allocation failure.
static void test_parse_int_array(void)
{
    static const char *inputs[] = {"", "0", "1,2,3", "5-8", "1,2,4-6,9", "-2,7,42"};
    for (size_t ii = 0; ii < ARRAY_SIZE(inputs); ii++) {
        for (int fail = -1; fail <= 0; fail++) {
            int *po = (int *)0x1, *pr = (int *)0x1;
            env_reset();
            alloc_fail_after = fail;
            int ro = oracle_parse_int_array(inputs[ii], strlen(inputs[ii]), &po);
            if (po && po != (void *)0x1)
                memcpy(ints_copy, po, sizeof(ints_copy));
            save_env();
            env_reset();
            alloc_fail_after = fail;
            int rr = parse_int_array(inputs[ii], strlen(inputs[ii]), &pr);
            check_int("parse_int_array return", ro, rr);
            check_ptr("parse_int_array pointer", po, pr);
            if (po && rr == 0)
                check_mem("parse_int_array values", ints_copy, pr, sizeof(ints_copy));
            check_env();

            env_reset();
            alloc_fail_after = fail;
            po = (int *)0x1;
            ro = oracle_parse_int_array_user(inputs[ii], strlen(inputs[ii]), &po);
            if (po && po != (void *)0x1)
                memcpy(ints_copy, po, sizeof(ints_copy));
            save_env();
            env_reset();
            alloc_fail_after = fail;
            pr = (int *)0x1;
            rr = parse_int_array_user(inputs[ii], strlen(inputs[ii]), &pr);
            check_int("parse_int_array_user return", ro, rr);
            check_ptr("parse_int_array_user pointer", po, pr);
            if (po && rr == 0)
                check_mem("parse_int_array_user values", ints_copy, pr, sizeof(ints_copy));
            check_env();
        }
    }
}

// Unescape state machine over special, octal, hex, unknown, and truncated
// escape sequences and several output-size limits.
static void test_unescape(void)
{
    static const char *inputs[] = {
        "plain", "a\\nb\\r\\t\\v\\f", "\\1\\12\\123\\477", "\\x1\\x41\\xff\\xzz",
        "\\a\\e\\\\\\\"q", "\\q\\8\\x", "slash\\", "\\123456",
    };
    static const unsigned int flag_cases[] = {
        UNESCAPE_SPACE, UNESCAPE_OCTAL, UNESCAPE_HEX, UNESCAPE_SPECIAL,
        UNESCAPE_SPACE | UNESCAPE_OCTAL | UNESCAPE_HEX | UNESCAPE_SPECIAL,
    };
    static const size_t sizes[] = {0, 1, 2, 3, 8, 64};
    for (size_t ii = 0; ii < ARRAY_SIZE(inputs); ii++) {
        for (size_t fi = 0; fi < ARRAY_SIZE(flag_cases); fi++) {
            for (size_t zi = 0; zi < ARRAY_SIZE(sizes); zi++) {
                env_reset();
                strcpy(buf_b, inputs[ii]);
                memset(buf_a, 0xa5, sizeof(buf_a));
                int ro = oracle_string_unescape(buf_b, buf_a, sizes[zi], flag_cases[fi]);
                memcpy(buf_copy, buf_a, sizeof(buf_a));
                save_env();
                env_reset();
                strcpy(buf_b, inputs[ii]);
                memset(buf_a, 0xa5, sizeof(buf_a));
                int rr = string_unescape(buf_b, buf_a, sizes[zi], flag_cases[fi]);
                check_int("unescape return", ro, rr);
                check_mem("unescape destination", buf_copy, buf_a, sizeof(buf_a));
                check_env();
            }
        }
    }
}

// Escape state machine over printable, ASCII, control, NUL, high-byte, and
// dictionary/append combinations with exact output-size accounting.
static void test_escape(void)
{
    static const unsigned int flag_cases[] = {
        ESCAPE_SPACE, ESCAPE_SPECIAL, ESCAPE_NULL, ESCAPE_OCTAL, ESCAPE_HEX,
        ESCAPE_NP | ESCAPE_HEX, ESCAPE_NA | ESCAPE_HEX,
        ESCAPE_NAP | ESCAPE_SPACE | ESCAPE_SPECIAL | ESCAPE_HEX,
        ESCAPE_NP | ESCAPE_APPEND | ESCAPE_HEX,
        ESCAPE_SPACE | ESCAPE_SPECIAL | ESCAPE_NULL | ESCAPE_OCTAL,
    };
    static const char *dicts[] = {(const char *)0, "\nabc\\\"", ""};
    static const size_t oszs[] = {0, 1, 2, 4, 16, 128};
    size_t input_len = sizeof(test_input_bytes) - 1;
    for (size_t fi = 0; fi < ARRAY_SIZE(flag_cases); fi++) {
        for (size_t di = 0; di < ARRAY_SIZE(dicts); di++) {
            for (size_t zi = 0; zi < ARRAY_SIZE(oszs); zi++) {
                env_reset();
                memset(buf_a, 0xa5, sizeof(buf_a));
                int ro = oracle_string_escape_mem(test_input_bytes, input_len, buf_a,
                                                  oszs[zi], flag_cases[fi], dicts[di]);
                memcpy(buf_copy, buf_a, sizeof(buf_a));
                save_env();
                env_reset();
                memset(buf_a, 0xa5, sizeof(buf_a));
                int rr = string_escape_mem(test_input_bytes, input_len, buf_a,
                                           oszs[zi], flag_cases[fi], dicts[di]);
                check_int("escape return", ro, rr);
                check_mem("escape destination", buf_copy, buf_a, sizeof(buf_a));
                check_env();
            }
        }
    }
}

// Quotable allocation family and file/cmdline integration paths.
static void test_quotable_family(void)
{
    static const char *inputs[] = {"", "plain", "a\nb\t\\\"", "\f\n\r\t\v\a\x1b\\\"", "high\xff"};
    for (size_t ii = 0; ii < ARRAY_SIZE(inputs); ii++) {
        for (int fail = -1; fail <= 0; fail++) {
            env_reset();
            alloc_fail_after = fail;
            char *po = oracle_kstrdup_quotable(inputs[ii], 0x777);
            memcpy(buf_copy, po ? po : "", 256);
            save_env();
            env_reset();
            alloc_fail_after = fail;
            char *pr = kstrdup_quotable(inputs[ii], 0x777);
            check_ptr("quotable pointer", po, pr);
            if (po)
                check_mem("quotable contents", buf_copy, pr, 256);
            check_env();

            env_reset();
            alloc_fail_after = fail;
            po = oracle_kstrdup_and_replace(inputs[ii], 'a', 'Z', 0x777);
            memcpy(buf_copy, po ? po : "", 256);
            save_env();
            env_reset();
            alloc_fail_after = fail;
            pr = kstrdup_and_replace(inputs[ii], 'a', 'Z', 0x777);
            check_ptr("and_replace pointer", po, pr);
            if (po)
                check_mem("and_replace contents", buf_copy, pr, 256);
            check_env();
        }
    }

    for (int mode = 0; mode <= 1; mode++) {
        env_reset();
        cmdline_mode = mode;
        char *po = oracle_kstrdup_quotable_cmdline((void *)0x1234, 0x777);
        memcpy(buf_copy, po ? po : "", 512);
        save_env();
        env_reset();
        cmdline_mode = mode;
        char *pr = kstrdup_quotable_cmdline((void *)0x1234, 0x777);
        check_ptr("cmdline pointer", po, pr);
        if (po)
            check_mem("cmdline contents", buf_copy, pr, 512);
        check_env();
    }

    for (int variant = 0; variant < 4; variant++) {
        env_reset();
        file_path_error = variant == 2;
        void *file = variant == 0 ? (void *)0 : (void *)0x4321;
        char *po = oracle_kstrdup_quotable_file(file, 0x777);
        memcpy(buf_copy, po ? po : "", 512);
        save_env();
        env_reset();
        file_path_error = variant == 2;
        file = variant == 0 ? (void *)0 : (void *)0x4321;
        char *pr = kstrdup_quotable_file(file, 0x777);
        check_ptr("file pointer", po, pr);
        if (po)
            check_mem("file contents", buf_copy, pr, 512);
        check_env();
    }
}

// Sequential string-array allocation, partial-failure cleanup, explicit free,
// and devres registration/error paths.
static void test_strarray_family(void)
{
    static const size_t ns[] = {0, 1, 4, 7};
    for (size_t ni = 0; ni < ARRAY_SIZE(ns); ni++) {
        for (int fail = -1; fail <= 2; fail++) {
            env_reset();
            alloc_fail_after = fail;
            char **po = oracle_kasprintf_strarray(0x777, "pre", ns[ni]);
            if (po)
                oracle_kfree_strarray(po, ns[ni]);
            save_env();
            env_reset();
            alloc_fail_after = fail;
            char **pr = kasprintf_strarray(0x777, "pre", ns[ni]);
            if (pr)
                kfree_strarray(pr, ns[ni]);
            check_ptr("strarray pointer", po, pr);
            check_env();
        }
    }

    for (int fail = -1; fail <= 2; fail++) {
        env_reset();
        alloc_fail_after = fail;
        char **po = oracle_devm_kasprintf_strarray((void *)0x5150, "dev", 4);
        save_env();
        env_reset();
        alloc_fail_after = fail;
        char **pr = devm_kasprintf_strarray((void *)0x5150, "dev", 4);
        check_ptr("devm strarray pointer", po, pr);
        check_env();
    }
}

// Whitespace, sysfs comparison, array matching, replacement, and padded copy.
static void test_small_helpers(void)
{
    static const char *space_inputs[] = {"", "abc", " abc", "\t\n abc \t ", " \t\n", (const char *)"\x85 abc"};
    for (size_t i = 0; i < ARRAY_SIZE(space_inputs); i++) {
        env_reset();
        strcpy(buf_b, space_inputs[i]);
        char *po = oracle_skip_spaces(buf_b);
        strcpy(buf_a, space_inputs[i]);
        char *pt = oracle_strim(buf_a);
        memcpy(buf_copy, buf_a, sizeof(buf_a));
        save_env();
        env_reset();
        strcpy(buf_b, space_inputs[i]);
        char *pr = skip_spaces(buf_b);
        strcpy(buf_a, space_inputs[i]);
        char *pu = strim(buf_a);
        check_ptr("skip_spaces pointer", po, pr);
        check_ptr("strim pointer", pt, pu);
        check_mem("strim contents", buf_copy, buf_a, sizeof(buf_a));
        check_env();
    }

    static const char *pairs[][2] = {
        {"", ""}, {"a", "a"}, {"a", "a\n"}, {"a\n", "a"}, {"a\n", "a\n"},
        {"abc", "abd"}, {"\n", ""}, {"a\nx", "a"},
    };
    for (size_t i = 0; i < ARRAY_SIZE(pairs); i++) {
        env_reset();
        bool bo = oracle_sysfs_streq(pairs[i][0], pairs[i][1]);
        save_env();
        env_reset();
        bool br = sysfs_streq(pairs[i][0], pairs[i][1]);
        check_int("sysfs_streq", bo, br);
        check_env();
    }

    static const char *array_vals[] = {"zero", "one\n", "two", (const char *)0, "unreached"};
    for (size_t i = 0; i < ARRAY_SIZE(array_vals); i++) {
        env_reset();
        const char *needle = array_vals[i] ? array_vals[i] : "missing";
        int mo = oracle_match_string(array_vals, (size_t)-1, needle);
        int so = oracle___sysfs_match_string(array_vals, (size_t)-1, needle);
        save_env();
        env_reset();
        int mr = match_string(array_vals, (size_t)-1, needle);
        int sr = __sysfs_match_string(array_vals, (size_t)-1, needle);
        check_int("match_string", mo, mr);
        check_int("__sysfs_match_string", so, sr);
        check_env();
    }

    env_reset();
    strcpy(buf_a, "abca-a-z");
    char *po = oracle_strreplace(buf_a, 'a', 'X');
    memcpy(buf_copy, buf_a, sizeof(buf_a));
    save_env();
    env_reset();
    strcpy(buf_a, "abca-a-z");
    char *pr = strreplace(buf_a, 'a', 'X');
    check_ptr("strreplace pointer", po, pr);
    check_mem("strreplace contents", buf_copy, buf_a, sizeof(buf_a));
    check_env();

    static const size_t copy_cases[][2] = {{16, 3}, {16, 16}, {8, 32}, {0, 0}, {4, 0}};
    for (size_t i = 0; i < ARRAY_SIZE(copy_cases); i++) {
        env_reset();
        memset(buf_a, 0xa5, sizeof(buf_a));
        memset(buf_b, 0x5a, sizeof(buf_b));
        oracle_memcpy_and_pad(buf_a, copy_cases[i][0], buf_b, copy_cases[i][1], 0x2e);
        memcpy(buf_copy, buf_a, sizeof(buf_a));
        save_env();
        env_reset();
        memset(buf_a, 0xa5, sizeof(buf_a));
        memset(buf_b, 0x5a, sizeof(buf_b));
        memcpy_and_pad(buf_a, copy_cases[i][0], buf_b, copy_cases[i][1], 0x2e);
        check_mem("memcpy_and_pad", buf_copy, buf_a, sizeof(buf_a));
        check_env();
    }
}

int main(void)
{
    harness_init();
    test_string_get_size();
    test_parse_int_array();
    test_unescape();
    test_escape();
    test_quotable_family();
    test_strarray_family();
    test_small_helpers();

    printf("string_helpers differential: checks=%llu failures=%llu\n", checks, failures);
    if (failures) {
        printf("RESULT: FAIL\n");
        return 1;
    }
    printf("RESULT: PASS\n");
    return 0;
}
