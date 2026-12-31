// Differential host harness: pristine Linux 7.3.7 lib/rust_vsprintf.o versus the
// genuine source-level Rust port.  Validation-only tooling; neither the
// harness nor the renamed oracle participates in the kernel build.
//
// The implementations share deterministic extern stubs.  Each formatting or
// scanning case is executed against fresh output storage, first through the
// oracle object and then through the Rust object; returns, complete output
// bytes, end pointers, conversion storage, mutable policy state, and semantic
// extern-call counts are compared.
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <stddef.h>

typedef unsigned char u8;
typedef uint16_t u16;
typedef uint32_t u32;
typedef uint64_t u64;
typedef int64_t s64;
typedef unsigned long ulong;
typedef unsigned long long ull;
typedef long long ll;

#define ARRAY_SIZE(x) (sizeof(x) / sizeof((x)[0]))
#define EBUSY 16
#define EINVAL 22
#define KSTRTOX_OVERFLOW (1U << 31)
#define AF_INET 2
#define AF_INET6 10

#define ESCAPE_SPACE 1U
#define ESCAPE_SPECIAL 2U
#define ESCAPE_NULL 4U
#define ESCAPE_OCTAL 8U
#define ESCAPE_NP 16U
#define ESCAPE_HEX 32U
#define ESCAPE_NA 64U
#define ESCAPE_NAP 128U
#define ESCAPE_APPEND 256U
#define ESCAPE_ANY (ESCAPE_SPACE|ESCAPE_SPECIAL|ESCAPE_NULL|ESCAPE_OCTAL)
#define ESCAPE_ANY_NP (ESCAPE_ANY|ESCAPE_NP)

// ---------------------------------------------------------------------------
// Oracle/Rust entry points.  Oracle definitions are renamed with objcopy.
// ---------------------------------------------------------------------------
extern int oracle_vsnprintf(char *buf, size_t size, const char *fmt, va_list args);
extern int oracle_vscnprintf(char *buf, size_t size, const char *fmt, va_list args);
extern int oracle_snprintf(char *buf, size_t size, const char *fmt, ...);
extern int oracle_sprintf(char *buf, const char *fmt, ...);
extern int oracle_vsprintf(char *buf, const char *fmt, va_list args);
extern int oracle_vsscanf(const char *buf, const char *fmt, va_list args);
extern int oracle_sscanf(const char *buf, const char *fmt, ...);
extern ull oracle_simple_strtoull(const char *cp, char **endp, unsigned int base);
extern ulong oracle_simple_strtoul(const char *cp, char **endp, unsigned int base);
extern long oracle_simple_strtol(const char *cp, char **endp, unsigned int base);
extern ll oracle_simple_strtoll(const char *cp, char **endp, unsigned int base);
extern int oracle_num_to_str(char *buf, int size, ull num, unsigned int len);
extern int oracle_ptr_to_hashval(const void *ptr, ulong *hashval);
extern void oracle_hash_pointers_finalize(bool slub_debug);
extern int oracle_init_hashval(void);
extern int oracle_fill_ptr_key(void *nb, ulong action, void *data);
extern int oracle_hash_mode_parse(char *str);
extern int oracle_no_hash_enable(char *str);
extern int oracle_debug_weak_enable(char *str);
extern int oracle_hash_pointers_mode;
extern unsigned char oracle_debug_boot_weak_hash;
extern unsigned char oracle_filled_random_ptr_key;
extern _Bool oracle_no_hash_pointers;
extern int oracle_kptr_restrict;

extern int rust_vsnprintf(char *buf, size_t size, const char *fmt, va_list args);
extern int rust_vscnprintf(char *buf, size_t size, const char *fmt, va_list args);
extern int rust_snprintf(char *buf, size_t size, const char *fmt, ...);
extern int rust_sprintf(char *buf, const char *fmt, ...);
extern int rust_vsprintf(char *buf, const char *fmt, va_list args);
extern int rust_vsscanf(const char *buf, const char *fmt, va_list args);
extern int rust_sscanf(const char *buf, const char *fmt, ...);
extern ull rust_simple_strtoull(const char *cp, char **endp, unsigned int base);
extern ulong rust_simple_strtoul(const char *cp, char **endp, unsigned int base);
extern long rust_simple_strtol(const char *cp, char **endp, unsigned int base);
extern ll rust_simple_strtoll(const char *cp, char **endp, unsigned int base);
extern int rust_num_to_str(char *buf, int size, ull num, unsigned int len);
extern int rust_ptr_to_hashval(const void *ptr, ulong *hashval);
extern void rust_hash_pointers_finalize(bool slub_debug);
extern int rust_init_hashval(void);
extern int rust_fill_ptr_key(void *nb, ulong action, void *data);
extern int rust_hash_mode_parse(char *str);
extern int rust_no_hash_enable(char *str);
extern int rust_debug_weak_enable(char *str);
extern int rust_hash_pointers_mode;
extern unsigned char rust_debug_boot_weak_hash;
extern unsigned char rust_filled_random_ptr_key;
extern _Bool rust_no_hash_pointers;
extern int rust_kptr_restrict;

// ---------------------------------------------------------------------------
// Kernel ctype/hex data and primitive memory/string externs.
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
const char hex_asc_upper[] = "0123456789ABCDEF";
const u8 guid_index[16] = {3,2,1,0,5,4,7,6,8,9,10,11,12,13,14,15};
const u8 uuid_index[16] = {0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15};

void *memcpy(void *dst, const void *src, size_t n)
{
    unsigned char *d = dst;
    const unsigned char *s = src;
    for (size_t i = 0; i < n; i++)
        d[i] = s[i];
    return dst;
}

void *memmove(void *dst, const void *src, size_t n)
{
    unsigned char *d = dst;
    const unsigned char *s = src;
    if ((uintptr_t)d < (uintptr_t)s) {
        for (size_t i = 0; i < n; i++)
            d[i] = s[i];
    } else {
        while (n--)
            d[n] = s[n];
    }
    return dst;
}

void *memset(void *dst, int c, size_t n)
{
    unsigned char *d = dst;
    for (size_t i = 0; i < n; i++)
        d[i] = (unsigned char)c;
    return dst;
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

char *strcpy(char *dst, const char *src)
{
    char *out = dst;
    while ((*dst++ = *src++))
        ;
    return out;
}

static int kisprint(unsigned char c) { return (_ctype[c] & (_P|_U|_L|_D|_SP)) != 0; }
static int kisascii(unsigned char c) { return c <= 0x7f; }
static int kisspace(unsigned char c) { return (_ctype[c] & _S) != 0; }
static int kisxdigit(unsigned char c) { return (_ctype[c] & (_D|_X)) != 0; }

char *skip_spaces(const char *str)
{
    while (kisspace((unsigned char)*str))
        str++;
    return (char *)str;
}

// ---------------------------------------------------------------------------
// Deterministic semantic externs.  Counts are indexed by implementation so a
// semantic difference in delegations is observable even when text happens to
// match.
// ---------------------------------------------------------------------------
enum {
    XC_PRINTK, XC_RNG, XC_FILL, XC_RNGEXEC, XC_PARSE_RADIX, XC_PARSE_LIMIT,
    XC_FIND_BIT, XC_FIND_ZERO, XC_COMPLEMENT, XC_SYMBOL, XC_ESCAPE,
    XC_TIME64, XC_FWN_NAME, XC_FWN_PREFIX, XC_FWN_PARENTS, XC_FWN_NTH,
    XC_FWN_PUT, XC_RUSTFMT, XC_PREEMPT_SCHED, XC_MAX
};
static unsigned long xcounts[2][XC_MAX];
static int impl_index;

struct notifier_block {
    int (*notifier_call)(struct notifier_block *, unsigned long, void *);
    struct notifier_block *next;
    int priority;
};

unsigned long __preempt_count = 1UL << 63; // separate-resched bit, no active irq
void preempt_schedule_thunk(void) { xcounts[impl_index][XC_PREEMPT_SCHED]++; }

int _printk(const char *fmt, ...)
{
    (void)fmt;
    xcounts[impl_index][XC_PRINTK]++;
    return 0;
}

void get_random_bytes(void *buf, int len)
{
    unsigned char *p = buf;
    xcounts[impl_index][XC_RNG]++;
    for (int i = 0; i < len; i++)
        p[i] = (unsigned char)(0x63 + i * 41 + (i >> 1));
}

int execute_with_initialized_rng(struct notifier_block *nb)
{
    xcounts[impl_index][XC_RNGEXEC]++;
    if (nb && nb->notifier_call)
        return nb->notifier_call(nb, 0, (void *)0);
    return 0;
}

const char *_parse_integer_fixup_radix(const char *s, unsigned int *base)
{
    xcounts[impl_index][XC_PARSE_RADIX]++;
    if (*base == 0) {
        if (s[0] == '0') {
            if ((s[1] | 0x20) == 'x' && kisxdigit((unsigned char)s[2]))
                *base = 16;
            else
                *base = 8;
        } else {
            *base = 10;
        }
    }
    if (*base == 16 && s[0] == '0' && (s[1] | 0x20) == 'x')
        s += 2;
    return s;
}

unsigned int _parse_integer_limit(const char *s, unsigned int base, ull *p,
                                  size_t max_chars, ull init)
{
    unsigned int rv, overflow = 0;
    ull res = init;
    xcounts[impl_index][XC_PARSE_LIMIT]++;
    for (rv = 0; rv < max_chars; rv++, s++) {
        unsigned int c = (unsigned char)*s;
        unsigned int lc = c | 0x20;
        unsigned int val;
        if ('0' <= c && c <= '9')
            val = c - '0';
        else if ('a' <= lc && lc <= 'f')
            val = lc - 'a' + 10;
        else
            break;
        if (val >= base)
            break;
        if (res & (~0ULL << 60)) {
            ull mul = res * base;
            if ((base && mul / base != res) || mul + val < mul) {
                res = ~0ULL;
                overflow = KSTRTOX_OVERFLOW;
            } else {
                res = mul + val;
            }
        } else {
            res = res * base + val;
        }
    }
    *p = res;
    return rv | overflow;
}

static int test_bit_index(const unsigned long *addr, unsigned long bit)
{
    return !!(addr[bit / (8 * sizeof(unsigned long))] &
              (1UL << (bit % (8 * sizeof(unsigned long)))));
}

unsigned long _find_next_bit(const unsigned long *addr, unsigned long size,
                             unsigned long offset)
{
    unsigned long i;
    xcounts[impl_index][XC_FIND_BIT]++;
    for (i = offset; i < size; i++)
        if (test_bit_index(addr, i))
            return i;
    return size;
}

unsigned long _find_next_zero_bit(const unsigned long *addr, unsigned long size,
                                  unsigned long offset)
{
    unsigned long i;
    xcounts[impl_index][XC_FIND_ZERO]++;
    for (i = offset; i < size; i++)
        if (!test_bit_index(addr, i))
            return i;
    return size;
}

void __bitmap_complement(unsigned long *dst, const unsigned long *src, unsigned int bits)
{
    unsigned int n = (bits + 63U) / 64U;
    xcounts[impl_index][XC_COMPLEMENT]++;
    for (unsigned int i = 0; i < n; i++)
        dst[i] = ~src[i];
}

static char *copy_lit(char *buf, const char *s)
{
    while (*s)
        *buf++ = *s++;
    *buf = 0;
    return buf;
}

int sprint_symbol(char *buffer, unsigned long address)
{
    xcounts[impl_index][XC_SYMBOL]++;
    char *p = copy_lit(buffer, "sym_");
    unsigned long v = address & 0xfff;
    *p++ = '+';
    *p++ = (char)('0' + (v % 10));
    *p = 0;
    return (int)strlen(buffer);
}
int sprint_symbol_build_id(char *buffer, unsigned long address)
{
    int n = sprint_symbol(buffer, address);
    strcpy(buffer + n, "[bid]");
    return n + 5;
}
int sprint_symbol_no_offset(char *buffer, unsigned long address)
{
    (void)address;
    xcounts[impl_index][XC_SYMBOL]++;
    strcpy(buffer, "sym_nooff");
    return 9;
}
int sprint_backtrace(char *buffer, unsigned long address)
{
    (void)address;
    xcounts[impl_index][XC_SYMBOL]++;
    strcpy(buffer, "backtrace_stub");
    return 14;
}
int sprint_backtrace_build_id(char *buffer, unsigned long address)
{
    (void)address;
    xcounts[impl_index][XC_SYMBOL]++;
    strcpy(buffer, "backtrace_bid");
    return 13;
}

// Exact string_escape_mem composition for the classes used by %pE.
static bool esc_pass(unsigned char c, char **dst, char *end)
{
    char *out = *dst;
    if (out < end)
        *out = (char)c;
    *dst = out + 1;
    return true;
}
static bool esc_emit2(unsigned char c, char to, char **dst, char *end)
{
    (void)c;
    char *out = *dst;
    if (out < end) *out = '\\';
    out++;
    if (out < end) *out = (char)to;
    out++;
    *dst = out;
    return true;
}
static bool esc_space(unsigned char c, char **dst, char *end)
{
    unsigned char to;
    switch (c) {
    case '\n': to='n'; break;
    case '\r': to='r'; break;
    case '\t': to='t'; break;
    case '\v': to='v'; break;
    case '\f': to='f'; break;
    default: return false;
    }
    return esc_emit2(c, to, dst, end);
}
static bool esc_special(unsigned char c, char **dst, char *end)
{
    unsigned char to;
    switch (c) {
    case '\\': to='\\'; break;
    case '\a': to='a'; break;
    case 27: to='e'; break;
    case '"': to='"'; break;
    default: return false;
    }
    return esc_emit2(c, to, dst, end);
}
static bool esc_null(unsigned char c, char **dst, char *end)
{
    if (c) return false;
    return esc_emit2(c, '0', dst, end);
}
static bool esc_octal(unsigned char c, char **dst, char *end)
{
    char *out = *dst;
    if (out < end)
        *out = '\\';
    out++;
    if (out < end)
        *out = (char)(((c >> 6) & 7) + '0');
    out++;
    if (out < end)
        *out = (char)(((c >> 3) & 7) + '0');
    out++;
    if (out < end)
        *out = (char)((c & 7) + '0');
    out++;
    *dst = out;
    return true;
}
static bool esc_hex(unsigned char c, char **dst, char *end)
{
    char *out = *dst;
    if (out < end)
        *out = '\\';
    out++;
    if (out < end)
        *out = 'x';
    out++;
    if (out < end)
        *out = hex_asc[c >> 4];
    out++;
    if (out < end)
        *out = hex_asc[c & 15];
    out++;
    *dst = out;
    return true;
}
static bool lit_contains(const char *s, unsigned char c)
{
    if (!s) return false;
    while (*s) {
        if ((unsigned char)*s == c) return true;
        s++;
    }
    return false;
}
int string_escape_mem(const char *src, size_t isz, char *dst, size_t osz,
                      unsigned int flags, const char *only)
{
    char *p = dst;
    char *end = p + osz;
    bool is_dict = only && *only;
    bool is_append = flags & ESCAPE_APPEND;
    xcounts[impl_index][XC_ESCAPE]++;
    while (isz--) {
        unsigned char c = (unsigned char)*src++;
        bool in_dict = is_dict && lit_contains(only, c);
        if (!(is_append || in_dict) && is_dict && esc_pass(c, &p, end))
            continue;
        if (!(is_append && in_dict) && kisascii(c) && kisprint(c) &&
            (flags & ESCAPE_NAP) && esc_pass(c, &p, end))
            continue;
        if (!(is_append && in_dict) && kisprint(c) &&
            (flags & ESCAPE_NP) && esc_pass(c, &p, end))
            continue;
        if (!(is_append && in_dict) && kisascii(c) &&
            (flags & ESCAPE_NA) && esc_pass(c, &p, end))
            continue;
        if ((flags & ESCAPE_SPACE) && esc_space(c, &p, end)) continue;
        if ((flags & ESCAPE_SPECIAL) && esc_special(c, &p, end)) continue;
        if ((flags & ESCAPE_NULL) && esc_null(c, &p, end)) continue;
        if ((flags & ESCAPE_OCTAL) && esc_octal(c, &p, end)) continue;
        if ((flags & ESCAPE_HEX) && esc_hex(c, &p, end)) continue;
        esc_pass(c, &p, end);
    }
    return (int)(p - dst);
}

// Kernel tm layout: five ints, padding, long year, two ints.
struct ktm {
    int tm_sec, tm_min, tm_hour, tm_mday, tm_mon;
    long tm_year;
    int tm_wday, tm_yday;
};
void time64_to_tm(s64 totalsecs, int offset, struct ktm *result)
{
    time_t t = (time_t)(totalsecs + offset);
    struct tm host;
    xcounts[impl_index][XC_TIME64]++;
    if (gmtime_r(&t, &host)) {
        result->tm_sec = host.tm_sec;
        result->tm_min = host.tm_min;
        result->tm_hour = host.tm_hour;
        result->tm_mday = host.tm_mday;
        result->tm_mon = host.tm_mon;
        result->tm_year = host.tm_year;
        result->tm_wday = host.tm_wday;
        result->tm_yday = host.tm_yday;
    } else {
        memset(result, 0, sizeof(*result));
    }
}

// Deterministic SipHash substitute: both implementations use the identical
// extern, so keyed-pointer equality tests the callers rather than the cipher.
ulong siphash_1u64(u64 value, const u64 key[2])
{
    u64 h = value ^ key[0] ^ (key[1] + 0x9e3779b97f4a7c15ULL);
    h ^= h >> 30; h *= 0xbf58476d1ce4e5b9ULL;
    h ^= h >> 27; h *= 0x94d049bb133111ebULL;
    h ^= h >> 31;
    return (ulong)h;
}

char *rust_fmt_argument(char *buf, char *end, const void *ptr)
{
    (void)ptr;
    xcounts[impl_index][XC_RUSTFMT]++;
    const char *s = "rust-arg";
    for (int i = 0; s[i]; i++) {
        if (buf + i < end)
            buf[i] = s[i];
    }
    return buf + 8;
}

// Fake fwnode tree.  Only the extern-facing parent/name/prefix/put behavior is
// modeled; both implementations consume exactly the same model.
struct list_head { struct list_head *next, *prev; };
struct fwnode_handle;
struct fwnode_operations {
    struct fwnode_handle *(*get)(struct fwnode_handle *);
    void (*put)(struct fwnode_handle *);
};
struct fwnode_handle {
    struct fwnode_handle *secondary;
    const struct fwnode_operations *ops;
    void *dev;
    struct list_head suppliers;
    struct list_head consumers;
    unsigned long flags;
};
static void fw_put(struct fwnode_handle *fw)
{
    (void)fw;
    xcounts[impl_index][XC_FWN_PUT]++;
}
static const struct fwnode_operations fw_ops = { 0, fw_put };
static struct fwnode_handle fw_root = { 0, &fw_ops, 0, {0,0}, {0,0}, 0 };
static struct fwnode_handle fw_mid = { 0, &fw_ops, 0, {0,0}, {0,0}, 0 };
static struct fwnode_handle fw_leaf = { 0, &fw_ops, 0, {0,0}, {0,0}, 0 };
static struct fwnode_handle *fw_parent(struct fwnode_handle *fw)
{
    if (fw == &fw_leaf) return &fw_mid;
    if (fw == &fw_mid) return &fw_root;
    return 0;
}
const char *fwnode_get_name(const struct fwnode_handle *fw)
{
    xcounts[impl_index][XC_FWN_NAME]++;
    if (fw == &fw_leaf) return "leaf";
    if (fw == &fw_mid) return "mid";
    if (fw == &fw_root) return "root";
    return "anon";
}
const char *fwnode_get_name_prefix(const struct fwnode_handle *fw)
{
    xcounts[impl_index][XC_FWN_PREFIX]++;
    return fw_parent((struct fwnode_handle *)fw) ? "/" : "";
}
int fwnode_count_parents(const struct fwnode_handle *fw)
{
    int n = 0;
    xcounts[impl_index][XC_FWN_PARENTS]++;
    while ((fw = (const struct fwnode_handle *)fw_parent((struct fwnode_handle *)fw)))
        n++;
    return n;
}
struct fwnode_handle *fwnode_get_nth_parent(struct fwnode_handle *fw, unsigned int depth)
{
    xcounts[impl_index][XC_FWN_NTH]++;
    for (unsigned int i = 0; i < depth && fw; i++)
        fw = fw_parent(fw);
    return fw;
}

// trace_print_flags tables.  Values are chosen to exercise exact mask matches,
// partial-mask rejection, ordering, separators, and hexadecimal leftovers.
struct trace_print_flags { unsigned long mask; const char *name; };
const struct trace_print_flags pageflag_names[] = {
    {1, "locked"}, {2, "writeback"}, {6, "dirtycombo"}, {0, 0}
};
const struct trace_print_flags gfpflag_names[] = {
    {0x10, "kmalloc"}, {0x20, "atomic"}, {0x30, "gfpcombo"}, {0, 0}
};
const struct trace_print_flags vmaflag_names[] = {
    {0x100, "read"}, {0x200, "write"}, {0x300, "rw"}, {0, 0}
};

// ---------------------------------------------------------------------------
// Comparison framework and generic ABI wrappers.
// ---------------------------------------------------------------------------
static unsigned long long checks;
static unsigned long long failures;
static int verbose_transcript;
#define BUFSZ 512
static char obuf[BUFSZ], rbuf[BUFSZ];

static u64 blob_hash(const void *data, size_t len)
{
    const unsigned char *p = data;
    u64 h = 1469598103934665603ULL;
    for (size_t i = 0; i < len; i++) {
        h ^= p[i];
        h *= 1099511628211ULL;
    }
    return h;
}

static void print_escaped(const char *s)
{
    const unsigned char *p = (const unsigned char *)s;
    while (*p) {
        unsigned char c = *p++;
        if (c >= 0x20 && c <= 0x7e && c != '\\')
            putchar(c);
        else
            printf("\\x%02x", c);
    }
}

static void note_fail(const char *kind, int line, const char *detail)
{
    failures++;
    if (failures <= 120)
        fprintf(stderr, "FAIL %s line %d: %s\n", kind, line, detail);
}

#define CHECK_INT(what, line, a, b) do { \
    long long _aa = (long long)(a), _bb = (long long)(b); \
    checks++; \
    if (verbose_transcript) \
        fprintf(stdout, "check=%llu scalar %s line %d oracle=%lld rust=%lld\n", checks, (what), (line), _aa, _bb); \
    if (_aa != _bb) { \
        char msg[160]; \
        fprintf(stderr, "FAIL %s line %d: oracle=%lld rust=%lld\n", (what), (line), _aa, _bb); \
        failures++; \
    } \
} while (0)

static void compare_fmt_result(int line, const char *fmt, int ro, int rr)
{
    checks++;
    if (verbose_transcript) {
        fprintf(stdout, "check=%llu fmt-ret line %d fmt=", checks, line);
        print_escaped(fmt);
        fprintf(stdout, " oracle=%d rust=%d\n", ro, rr);
    }
    if (ro != rr) {
        failures++;
        if (failures <= 120)
            fprintf(stderr, "FAIL fmt-ret line %d fmt=%s oracle=%d rust=%d\n", line, fmt, ro, rr);
    }
    checks++;
    if (verbose_transcript) {
        fprintf(stdout, "check=%llu fmt-bytes line %d fmt=", checks, line);
        print_escaped(fmt);
        fprintf(stdout, " hash=%016llx text='", (unsigned long long)blob_hash(obuf, BUFSZ));
        print_escaped(obuf);
        fprintf(stdout, "'\n");
    }
    if (memcmp(obuf, rbuf, BUFSZ) != 0) {
        failures++;
        if (failures <= 120) {
            int pos = 0;
            while (pos < BUFSZ && obuf[pos] == rbuf[pos]) pos++;
            fprintf(stderr, "FAIL fmt-bytes line %d fmt=%s firstdiff=%d oracle=%02x rust=%02x oracle-str='%s' rust-str='%s'\n",
                    line, fmt, pos, (unsigned char)obuf[pos], (unsigned char)rbuf[pos], obuf, rbuf);
        }
    }
}

static int call_vs_oracle(char *buf, size_t size, const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    int r = oracle_vsnprintf(buf, size, fmt, ap);
    va_end(ap);
    return r;
}
static int call_vs_rust(char *buf, size_t size, const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    int r = rust_vsnprintf(buf, size, fmt, ap);
    va_end(ap);
    return r;
}
static int call_vsc_oracle(char *buf, size_t size, const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    int r = oracle_vscnprintf(buf, size, fmt, ap);
    va_end(ap);
    return r;
}
static int call_vsc_rust(char *buf, size_t size, const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    int r = rust_vscnprintf(buf, size, fmt, ap);
    va_end(ap);
    return r;
}
static int call_vsp_oracle(char *buf, const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    int r = oracle_vsprintf(buf, fmt, ap);
    va_end(ap);
    return r;
}
static int call_vsp_rust(char *buf, const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    int r = rust_vsprintf(buf, fmt, ap);
    va_end(ap);
    return r;
}

#define FMTCASE(size, fmt, ...) do { \
    int _ro, _rr; \
    memset(obuf, 0xa5, BUFSZ); memset(rbuf, 0xa5, BUFSZ); \
    impl_index = 0; _ro = call_vs_oracle(obuf, (size), (fmt), ##__VA_ARGS__); \
    impl_index = 1; _rr = call_vs_rust(rbuf, (size), (fmt), ##__VA_ARGS__); \
    compare_fmt_result(__LINE__, (fmt), _ro, _rr); \
} while (0)

#define VSCASE(size, fmt, ...) do { \
    int _ro, _rr; \
    memset(obuf, 0xa5, BUFSZ); memset(rbuf, 0xa5, BUFSZ); \
    impl_index = 0; _ro = call_vsc_oracle(obuf, (size), (fmt), ##__VA_ARGS__); \
    impl_index = 1; _rr = call_vsc_rust(rbuf, (size), (fmt), ##__VA_ARGS__); \
    compare_fmt_result(__LINE__, (fmt), _ro, _rr); \
} while (0)

#define SNPRINTFCASE(size, fmt, ...) do { \
    int _ro, _rr; \
    memset(obuf, 0xa5, BUFSZ); memset(rbuf, 0xa5, BUFSZ); \
    impl_index = 0; _ro = oracle_snprintf(obuf, (size), (fmt), ##__VA_ARGS__); \
    impl_index = 1; _rr = rust_snprintf(rbuf, (size), (fmt), ##__VA_ARGS__); \
    compare_fmt_result(__LINE__, (fmt), _ro, _rr); \
} while (0)

#define VSPRINTFCASE(fmt, ...) do { \
    int _ro, _rr; \
    memset(obuf, 0xa5, BUFSZ); memset(rbuf, 0xa5, BUFSZ); \
    impl_index = 0; _ro = call_vsp_oracle(obuf, (fmt), ##__VA_ARGS__); \
    impl_index = 1; _rr = call_vsp_rust(rbuf, (fmt), ##__VA_ARGS__); \
    compare_fmt_result(__LINE__, (fmt), _ro, _rr); \
} while (0)

#define SPRINTFCASE(fmt, ...) do { \
    int _ro, _rr; \
    memset(obuf, 0xa5, BUFSZ); memset(rbuf, 0xa5, BUFSZ); \
    impl_index = 0; _ro = oracle_sprintf(obuf, (fmt), ##__VA_ARGS__); \
    impl_index = 1; _rr = rust_sprintf(rbuf, (fmt), ##__VA_ARGS__); \
    compare_fmt_result(__LINE__, (fmt), _ro, _rr); \
} while (0)

struct scanout {
    int d, n, n2;
    unsigned int u;
    unsigned int x;
    long l;
    unsigned long ul;
    long long llv;
    unsigned long long ull;
    short h;
    unsigned short uh;
    signed char hh;
    unsigned char uhh;
    size_t z;
    ptrdiff_t t;
    char c, c2, c3;
    char s[80];
    char tail[40];
    char s2[40];
};

static void scan_compare(int line, const char *input, const char *fmt,
                         int ro, int rr, const struct scanout *so,
                         const struct scanout *sr)
{
    checks++;
    if (verbose_transcript) {
        fprintf(stdout, "check=%llu scan-ret line %d input='", checks, line);
        print_escaped(input);
        fprintf(stdout, "' fmt=");
        print_escaped(fmt);
        fprintf(stdout, " oracle=%d rust=%d\n", ro, rr);
    }
    if (ro != rr) {
        failures++;
        if (failures <= 120)
            fprintf(stderr, "FAIL scan-ret line %d input='%s' fmt=%s oracle=%d rust=%d\n", line, input, fmt, ro, rr);
    }
    checks++;
    if (verbose_transcript) {
        fprintf(stdout, "check=%llu scan-out line %d input='", checks, line);
        print_escaped(input);
        fprintf(stdout, "' fmt=");
        print_escaped(fmt);
        fprintf(stdout, " hash=%016llx\n", (unsigned long long)blob_hash(so, sizeof(*so)));
    }
    if (memcmp(so, sr, sizeof(*so)) != 0) {
        failures++;
        if (failures <= 120) {
            const unsigned char *a=(const unsigned char *)so, *b=(const unsigned char *)sr;
            size_t pos=0;
            while (pos < sizeof(*so) && a[pos] == b[pos]) pos++;
            fprintf(stderr, "FAIL scan-out line %d input='%s' fmt=%s byte=%zu oracle=%02x rust=%02x od=%d rd=%d on=%d rn=%d os='%s' rs='%s'\n",
                    line, input, fmt, pos, a[pos], b[pos], so->d, sr->d, so->n, sr->n, so->s, sr->s);
        }
    }
}

#define SCAN_PREP() \
    struct scanout so, sr; \
    memset(&so, 0xa5, sizeof(so)); memset(&sr, 0xa5, sizeof(sr))

#define SCAN2(input, fmt, member1, member2) do { \
    SCAN_PREP(); int _ro, _rr; \
    impl_index=0; _ro = oracle_sscanf((input), (fmt), &so.member1, &so.member2); \
    impl_index=1; _rr = rust_sscanf((input), (fmt), &sr.member1, &sr.member2); \
    scan_compare(__LINE__, (input), (fmt), _ro, _rr, &so, &sr); \
} while (0)

#define SCAN3(input, fmt, member1, member2, member3) do { \
    SCAN_PREP(); int _ro, _rr; \
    impl_index=0; _ro = oracle_sscanf((input), (fmt), &so.member1, &so.member2, &so.member3); \
    impl_index=1; _rr = rust_sscanf((input), (fmt), &sr.member1, &sr.member2, &sr.member3); \
    scan_compare(__LINE__, (input), (fmt), _ro, _rr, &so, &sr); \
} while (0)

// %pV ABI exerciser.  The inner va_list remains live across the outer call;
// passing the same va_format twice proves upstream's va_copy/non-consuming
// behavior.
struct va_format { const char *fmt; va_list *va; };
static int eval_pva_oracle(char *buf, size_t size, const char *outer, const char *innerfmt, ...)
{
    va_list inner;
    va_start(inner, innerfmt);
    struct va_format vf = { innerfmt, &inner };
    int r = call_vs_oracle(buf, size, outer, &vf, &vf);
    va_end(inner);
    return r;
}
static int eval_pva_rust(char *buf, size_t size, const char *outer, const char *innerfmt, ...)
{
    va_list inner;
    va_start(inner, innerfmt);
    struct va_format vf = { innerfmt, &inner };
    int r = call_vs_rust(buf, size, outer, &vf, &vf);
    va_end(inner);
    return r;
}
#define PVACASE(outer, innerfmt, ...) do { \
    int _ro, _rr; \
    memset(obuf, 0xa5, BUFSZ); memset(rbuf, 0xa5, BUFSZ); \
    impl_index=0; _ro = eval_pva_oracle(obuf, BUFSZ, (outer), (innerfmt), ##__VA_ARGS__); \
    impl_index=1; _rr = eval_pva_rust(rbuf, BUFSZ, (outer), (innerfmt), ##__VA_ARGS__); \
    compare_fmt_result(__LINE__, (outer), _ro, _rr); \
} while (0)

#define PVACASE_SIZE(size, outer, innerfmt, ...) do { \
    int _ro, _rr; \
    memset(obuf, 0xa5, BUFSZ); memset(rbuf, 0xa5, BUFSZ); \
    impl_index=0; _ro = eval_pva_oracle(obuf, (size), (outer), (innerfmt), ##__VA_ARGS__); \
    impl_index=1; _rr = eval_pva_rust(rbuf, (size), (outer), (innerfmt), ##__VA_ARGS__); \
    compare_fmt_result(__LINE__, (outer), _ro, _rr); \
} while (0)

// Layouts for kernel-specific pointer inputs.
struct resource {
    u64 start, end;
    const char *name;
    unsigned long flags, desc;
    void *parent, *sibling, *child;
};
struct range { u64 start, end; };
struct ktimespec64 { s64 tv_sec; long tv_nsec; };
struct rtc_time_k { int sec,min,hour,mday,mon,year,wday,yday,isdst; };
struct sockaddr_in_k {
    unsigned short family;
    u16 port;
    u32 addr;
    unsigned char zero[8];
};
struct sockaddr_in6_k {
    unsigned short family;
    u16 port;
    u32 flowinfo;
    unsigned char addr[16];
    u32 scope_id;
};
struct fake_dentry {
    unsigned char pad[0x18];
    struct fake_dentry *parent;
    unsigned char pad2[8];
    const char *name;
};
struct fake_file {
    unsigned char pad[0x48];
    struct fake_dentry *dentry;
};

static void test_integer_string_formats(void)
{
    int ivals[] = {0, 1, -1, 42, -42, 2147483647, (int)0x80000000U};
    unsigned int uvals[] = {0, 1, 9, 10, 42, 0x7fffffffU, 0x80000000U, 0xffffffffU};
    long long lls[] = {0, 1, -1, 123456789012345LL, -123456789012345LL,
                       9223372036854775807LL, (long long)0x8000000000000000ULL};
    static const char *ifmts[] = {
        "%d", "%i", "%5d", "%-5d|", "%+d", "% d", "%05d", "%.0d", "%.1d", "%.7d",
        "%12.7d|", "%-12.7d|", "%+012d", "%08x", "%-#12x|", "%.0x", "%.10x", "%o", "%u"
    };
    for (size_t fi = 0; fi < ARRAY_SIZE(ifmts); fi++) {
        for (size_t vi = 0; vi < ARRAY_SIZE(ivals); vi++)
            FMTCASE(BUFSZ, ifmts[fi], ivals[vi]);
    }
    FMTCASE(BUFSZ, "%#x|%#X|%#o", 0, 0, 0);
    FMTCASE(BUFSZ, "%#x|%#X|%#o", 42U, 42U, 42U);
    FMTCASE(BUFSZ, "%%|x%%y|%%%%");
    FMTCASE(BUFSZ, "%c|%c|%3c|%-3c|", 'A', 0, 'z', 'q');
    FMTCASE(BUFSZ, "%s|%.3s|%8s|%-8s|%.0s", "abcdef", "abcdef", "xy", "xy", "abcdef");
    FMTCASE(BUFSZ, "%s", (char *)0);
    FMTCASE(BUFSZ, "%s", (char *)(long)-12);
    for (size_t vi = 0; vi < ARRAY_SIZE(uvals); vi++) {
        FMTCASE(BUFSZ, "%u|%o|%x|%X|%#x|%#X|%#o|%08X", uvals[vi], uvals[vi], uvals[vi], uvals[vi], uvals[vi], uvals[vi], uvals[vi], uvals[vi]);
    }
    for (size_t vi = 0; vi < ARRAY_SIZE(lls); vi++) {
        FMTCASE(BUFSZ, "%lld|%lli|%llu|%llx|%llX|%llo", lls[vi], lls[vi], (ull)lls[vi], (ull)lls[vi], (ull)lls[vi], (ull)lls[vi]);
        FMTCASE(BUFSZ, "%ld|%lu|%lx|%lo", (long)lls[vi], (ulong)lls[vi], (ulong)lls[vi], (ulong)lls[vi]);
    }
    FMTCASE(BUFSZ, "%hhd|%hd|%hhu|%hu|%hhx|%hx", 0x1ff, 0x1ffff, 0x1ff, 0x1ffff, 0x1ff, 0x1ffff);
    FMTCASE(BUFSZ, "%zd|%zu|%zx|%td", (ptrdiff_t)-12345, (size_t)123456789, (size_t)0xabcdef, (ptrdiff_t)-77);
    FMTCASE(BUFSZ, "%*d|%*d|%-*d|", 7, 42, -7, 42, 9, -42);
    FMTCASE(BUFSZ, "%.*d|%.*d|%*.*d", 0, 0, 6, 42, -9, 7, 42);
    FMTCASE(BUFSZ, "%*d|", 8388607, 42);
    FMTCASE(BUFSZ, "%*d|", 8388608, 42);
    FMTCASE(BUFSZ, "%*d|", 2147483647, 42);
    FMTCASE(BUFSZ, "%*d|", -8388607, 42);
    FMTCASE(BUFSZ, "%*d|", -8388608, 42);
    FMTCASE(BUFSZ, "%*d|", (int)0x80000000U, 42);
    FMTCASE(BUFSZ, "%.*d|", 32767, 42);
    FMTCASE(BUFSZ, "%.*d|", 32768, 42);
    FMTCASE(BUFSZ, "%.*d|", 2147483647, 42);
    FMTCASE(BUFSZ, "%.*s|", -1, "abcdef");
    FMTCASE(BUFSZ, "%llp|%lp|%hhp", (void *)obuf, (void *)obuf, (void *)obuf);
    FMTCASE(BUFSZ, "%lls|%hs|%hc", "abcdef", "abcdef", 'x');
    FMTCASE(BUFSZ, "%\x80|%n|%[]", 1, 2);
    FMTCASE(BUFSZ, "%999999999999999999999d|", 42);
    FMTCASE(BUFSZ, "%.99999999999999999999d|", 42);
    FMTCASE(BUFSZ, "%y|%q|%qd|%Ld|%hhq|end", 1, 2, 3, 4, 5);
    FMTCASE(BUFSZ, "trailing-%");
    FMTCASE(BUFSZ, "%0*d", 8, 42);
    FMTCASE(BUFSZ, "%08.3d|%-08.3d|%+08.3d", 42, 42, 42);
    FMTCASE(BUFSZ, "%5%|%-5%|%05%|");
    FMTCASE(BUFSZ, "%*c|%-*c|", 5, 'x', 5, 'y');
    FMTCASE((size_t)2147483648ULL, "%d", 42);
    FMTCASE(BUFSZ, "%-99999999999999999999d|", 42);

    // Truncation boundaries use the same long return value but distinct
    // terminator positions.
    for (size_t sz = 0; sz < 12; sz++)
        FMTCASE(sz, "%s-%08d-", "abcdef", -123);
    VSCASE(7, "%s-%08d-", "abcdef", -123);
    VSCASE(0, "%s", "abcdef");
    VSPRINTFCASE("%d %s %llx", -42, "rust_vsprintf", 0x123456789abcdefULL);
    SNPRINTFCASE(11, "%d:%s", -1234, "abcdef");
    SNPRINTFCASE(0, "%d:%s", -1234, "abcdef");
    SPRINTFCASE("%x/%o/%s", 0xabcU, 0755U, "rust_sprintf");
}

static void test_num_to_str_and_simple_parsers(void)
{
    ull nums[] = {0, 1, 9, 10, 999, 123456789, 0xffffffffULL, 0xffffffffffffffffULL};
    unsigned short lens[] = {0, 1, 2, 5, 16};
    for (size_t ni = 0; ni < ARRAY_SIZE(nums); ni++) {
        for (size_t li = 0; li < ARRAY_SIZE(lens); li++) {
            memset(obuf, 0xa5, BUFSZ); memset(rbuf, 0xa5, BUFSZ);
            impl_index=0; int ro = oracle_num_to_str(obuf, BUFSZ, nums[ni], lens[li]);
            impl_index=1; int rr = rust_num_to_str(rbuf, BUFSZ, nums[ni], lens[li]);
            compare_fmt_result(__LINE__, "rust_num_to_str", ro, rr);
        }
    }

    {
        ull nvals[] = {0, 7, 123, 999999999999999999ULL};
        unsigned int widths[] = {0, 1, 2, 5, 16, 20, 32};
        int sizes[] = {0, 1, 2, 5, 10, 20, 32};
        for (size_t ni = 0; ni < ARRAY_SIZE(nvals); ni++) {
            for (size_t wi = 0; wi < ARRAY_SIZE(widths); wi++) {
                for (size_t si = 0; si < ARRAY_SIZE(sizes); si++) {
                    memset(obuf, 0xa5, BUFSZ); memset(rbuf, 0xa5, BUFSZ);
                    impl_index=0; int ro = oracle_num_to_str(obuf, sizes[si], nvals[ni], widths[wi]);
                    impl_index=1; int rr = rust_num_to_str(rbuf, sizes[si], nvals[ni], widths[wi]);
                    compare_fmt_result(__LINE__, "num_to_str-size", ro, rr);
                }
            }
        }
    }

    static const char *texts[] = {
        "0", "1", "9", "10", "077", "0x1f", "0XABCDEF", "-1", "+1", "--1",
        "18446744073709551615", "18446744073709551616", "999999999999999999999999",
        "0x", "0xg", "z123", " 12", ""
    };
    unsigned int bases[] = {0, 2, 8, 10, 16};
    for (size_t ti = 0; ti < ARRAY_SIZE(texts); ti++) {
        for (size_t bi = 0; bi < ARRAY_SIZE(bases); bi++) {
            char *eo = (char *)0x1, *er = (char *)0x1;
            impl_index=0; ull ao = oracle_simple_strtoull(texts[ti], &eo, bases[bi]);
            impl_index=1; ull ar = rust_simple_strtoull(texts[ti], &er, bases[bi]);
            CHECK_INT("strtoull-ret", __LINE__, (ll)ao, (ll)ar);
            CHECK_INT("strtoull-endoff", __LINE__, eo ? eo - texts[ti] : -99, er ? er - texts[ti] : -99);

            eo = (char *)0x1; er = (char *)0x1;
            impl_index=0; ulong lo = oracle_simple_strtoul(texts[ti], &eo, bases[bi]);
            impl_index=1; ulong lr = rust_simple_strtoul(texts[ti], &er, bases[bi]);
            CHECK_INT("strtoul-ret", __LINE__, (ll)lo, (ll)lr);
            CHECK_INT("strtoul-endoff", __LINE__, eo ? eo - texts[ti] : -99, er ? er - texts[ti] : -99);

            eo = (char *)0x1; er = (char *)0x1;
            impl_index=0; long so = oracle_simple_strtol(texts[ti], &eo, bases[bi]);
            impl_index=1; long sr = rust_simple_strtol(texts[ti], &er, bases[bi]);
            CHECK_INT("strtol-ret", __LINE__, so, sr);
            CHECK_INT("strtol-endoff", __LINE__, eo ? eo - texts[ti] : -99, er ? er - texts[ti] : -99);

            eo = (char *)0x1; er = (char *)0x1;
            impl_index=0; ll llo = oracle_simple_strtoll(texts[ti], &eo, bases[bi]);
            impl_index=1; ll llr = rust_simple_strtoll(texts[ti], &er, bases[bi]);
            CHECK_INT("strtoll-ret", __LINE__, llo, llr);
            CHECK_INT("strtoll-endoff", __LINE__, eo ? eo - texts[ti] : -99, er ? er - texts[ti] : -99);
        }
    }
}

static void test_scanf(void)
{
    SCAN2("123 rest", "%d%n", d, n);
    SCAN2("   -123rest", "%d%n", d, n);
    SCAN2("+42x", "%i%n", d, n);
    SCAN2("0x1fZ", "%i%n", d, n);
    SCAN2("010", "%i%n", d, n);
    SCAN2("deadbeef", "%x%n", x, n);
    SCAN2("0Xabcdef", "%x%n", x, n);
    SCAN2("777", "%o%n", u, n);
    SCAN2("4294967295", "%u%n", u, n);
    SCAN2("4294967296", "%u%n", u, n);
    SCAN2("-1", "%u%n", u, n);
    SCAN2("18446744073709551615", "%llu%n", ull, n);
    SCAN2("18446744073709551616", "%llu%n", ull, n);
    SCAN2("-9223372036854775808", "%lld%n", llv, n);
    SCAN2("9223372036854775808", "%lld%n", llv, n);
    SCAN2("32768", "%hd%n", h, n);
    SCAN2("65535", "%hu%n", uh, n);
    SCAN2("128", "%hhd%n", hh, n);
    SCAN2("255", "%hhu%n", uhh, n);
    SCAN2("1234567890123", "%ld%n", l, n);
    SCAN2("1234567890123", "%lu%n", ul, n);
    SCAN2("12345", "%zd%n", z, n);
    SCAN2("-12345", "%td%n", t, n);
    SCAN2("12abcd", "%3d%n", d, n);
    SCAN2("abcdef", "%3x%n", x, n);
    SCAN2("  abc def", "%s%n", s, n);
    SCAN2("abcdef gh", "%4s%n", s, n);
    SCAN3("x yz", "%c%c%c", c, c2, c3);
    SCAN2("  x", "%c%n", c, n);
    SCAN2("  x", " %c%n", c, n);
    SCAN3("abc 123", "%s %d%n", s, d, n);
    SCAN3("abc\t\n123", "%s%d%n", s, d, n);
    SCAN2("abc", "abc%n", n, n2);
    SCAN2("abc", "abd%n", n, n2);
    SCAN2("a%z", "a%%c%n", c, n);
    SCAN2("123", "%*d%n", n, n2);
    SCAN2("123x", "%*d%c%n", c, n);
    SCAN2("", "%d%n", d, n);
    SCAN2("zz", "%d%n", d, n);
    SCAN2("%", "%%", n, n2);
    SCAN2("   7", "  %d%n", d, n);
    SCAN2("7", "%d%%", d, n);
    SCAN2("7", "%d%%x", d, n);
    SCAN2("123", "%y%n", d, n);
    SCAN2("123", "%qd%n", d, n);
    SCAN2("-123", "%zd%n", z, n);
    SCAN2("123", "%zu%n", z, n);
    SCAN2("-1", "%zd%n", z, n);
    SCAN2("1234567890123", "%Ld%n", llv, n);
    SCAN2("1234567890123", "%li%n", l, n);
    SCAN2("-1", "%1d%n", d, n);
    SCAN2("-1", "%2d%n", d, n);
    SCAN2("7", "%0d%n", d, n);
    SCAN2("7", "%01d%n", d, n);
    SCAN2("123", "%65536d%n", d, n);
    SCAN2("123", "%32768d%n", d, n);
    SCAN2("123", "%32767d%n", d, n);
    SCAN2("abcde", "%3c%n", s, n);
    SCAN2("abc def", "%2[abc]%n", s, n);
    SCAN2("cbaX", "%3[^x]%n", s, n);
    SCAN3("00:0a:95", "%2[^:]:%2[^:]", s, tail, n);
    SCAN3("00:0a:95", "%2[^:]:%2[^:]:%2[^:]", s, tail, s2);
    SCAN2("abc", "%[]%n", s, n);
    SCAN2("abc", "%[abc]%n", s, n);
    SCAN2("xyz", "%4[^abc]%n", s, n);
    SCAN2("abc", "%2*abc%n", n, n2);
    SCAN2("abc def", "%*[abc]%n", n, n2);
    SCAN2("12 34", "%d%*d%n", d, n);
    SCAN2("a", "%c%%", c, n);

    // rust_vsscanf ABI: use normal wrapper-generated va_list objects exactly as for
    // rust_vsnprintf.  The input deliberately exercises width, assignment count,
    // and integer promotion.
    SCAN3("  -12 abc", "%d %s%n", d, s, n);
}


// ---------------------------------------------------------------------------
// Deterministic generated matrices.  These are not random oracle tests in the
// probabilistic sense: every byte is fixed by the xorshift sequence below, so
// reproducing the harness reproduces exactly the same oracle/Rust comparison.
// ---------------------------------------------------------------------------
static u64 fuzz_state = 0x16b20261231dULL;
static unsigned int fuzz32(void)
{
    fuzz_state ^= fuzz_state << 13;
    fuzz_state ^= fuzz_state >> 7;
    fuzz_state ^= fuzz_state << 17;
    return (unsigned int)(fuzz_state >> 16);
}

static void run_numeric_generated(const char *fmt, int lm, ull val, size_t size)
{
    switch (lm) {
    case 0: FMTCASE(size, fmt, (int)val); break;
    case 1: FMTCASE(size, fmt, (int)(signed char)val); break;
    case 2: FMTCASE(size, fmt, (int)(short)val); break;
    case 3: FMTCASE(size, fmt, (long)val); break;
    case 4: FMTCASE(size, fmt, (long long)val); break;
    case 5: FMTCASE(size, fmt, (long long)val); break;
    default: FMTCASE(size, fmt, (long long)val); break;
    }
}

static void test_printf_integer_fuzz(void)
{
    static const char flagchars[] = "-+ #0";
    static const char *lms[] = {"", "hh", "h", "l", "ll", "z", "t"};
    static const char convs[] = "diuxXo";
    static const size_t sizes[] = {0, 1, 2, 7, 32, BUFSZ};
    for (int iter = 0; iter < 420; iter++) {
        char fmt[80];
        int pos = 0;
        unsigned int fmask = fuzz32() & 31;
        int lm = (int)(fuzz32() % 7);
        char conv = convs[fuzz32() % 6];
        size_t size = sizes[iter % (int)ARRAY_SIZE(sizes)];
        ull val;
        fmt[pos++] = '%';
        // Emit a deterministic subset without duplicate flag letters.
        for (unsigned int fi = 0; fi < 5; fi++) {
            if (fmask & (1U << fi)) {
                int other = -1;
                for (int q = 0; q < pos; q++)
                    if (fmt[q] == flagchars[fi]) other = q;
                if (other < 0)
                    fmt[pos++] = flagchars[fi];
            }
        }
        unsigned int width_mode = fuzz32() % 5;
        if (width_mode != 0) {
            unsigned int width = width_mode == 1 ? 0 : (fuzz32() % 30);
            if (width >= 10)
                fmt[pos++] = (char)('0' + width / 10);
            fmt[pos++] = (char)('0' + width % 10);
        }
        if ((fuzz32() % 3) == 0) {
            unsigned int prec = fuzz32() % 14;
            fmt[pos++] = '.';
            if (prec >= 10)
                fmt[pos++] = (char)('0' + prec / 10);
            fmt[pos++] = (char)('0' + prec % 10);
        }
        const char *l = lms[lm];
        while (*l)
            fmt[pos++] = *l++;
        fmt[pos++] = conv;
        fmt[pos++] = '|';
        fmt[pos] = 0;

        switch (lm) {
        case 0: val = (ull)(int)(0x80000000U + fuzz32()); break;
        case 1: val = (ull)(int)(signed char)fuzz32(); break;
        case 2: val = (ull)(int)(short)fuzz32(); break;
        default:
            val = ((ull)fuzz32() << 32) | fuzz32();
            if ((iter & 7) == 0) val = 0;
            if ((iter & 7) == 1) val = ~0ULL;
            if ((iter & 7) == 2) val = 0x7fffffffffffffffULL;
            if ((iter & 7) == 3) val = 0x8000000000000000ULL;
            break;
        }
        run_numeric_generated(fmt, lm, val, size);
    }
}

static int conversion_is_signed(char c)
{
    return c == 'd' || c == 'i';
}

static void test_scanf_fuzz(void)
{
    static const char convs[] = "diuxo";
    static const char *quals[] = {"", "hh", "h", "l", "L", "z"};
    static const char digits_dec[] = "0123456789";
    static const char digits_hex[] = "0123456789abcdefABCDEF";
    for (int iter = 0; iter < 320; iter++) {
        char conv = convs[fuzz32() % 5];
        int qi = (int)(fuzz32() % 6);
        int signmode = (int)(fuzz32() % 5);
        int lead = (int)(fuzz32() % 3);
        int ndig = 1 + (int)(fuzz32() % 18);
        int widthsel = (int)(fuzz32() % 8);
        char fmt[48];
        char input[96];
        int fp = 0, ip = 0;
        fmt[fp++] = '%';
        if (widthsel != 0) {
            unsigned int width;
            if (widthsel == 1) width = 1;
            else if (widthsel == 2) width = 32767;
            else if (widthsel == 3) width = 32768;
            else if (widthsel == 4) width = 65536;
            else width = 2 + (fuzz32() % 20);
            if (width >= 10000) fmt[fp++] = (char)('0' + width / 10000);
            if (width >= 1000) fmt[fp++] = (char)('0' + (width / 1000) % 10);
            if (width >= 100) fmt[fp++] = (char)('0' + (width / 100) % 10);
            if (width >= 10) fmt[fp++] = (char)('0' + (width / 10) % 10);
            fmt[fp++] = (char)('0' + width % 10);
        }
        const char *q = quals[qi];
        while (*q)
            fmt[fp++] = *q++;
        fmt[fp++] = conv;
        fmt[fp++] = '%';
        fmt[fp++] = 'n';
        fmt[fp] = 0;

        for (int z = 0; z < lead; z++)
            input[ip++] = (z & 1) ? '\t' : ' ';
        if (signmode == 1)
            input[ip++] = '-';
        else if (signmode == 2)
            input[ip++] = '+';
        if ((conv == 'x' || conv == 'i') && (fuzz32() % 3) == 0) {
            input[ip++] = '0';
            input[ip++] = (fuzz32() & 1) ? 'x' : 'X';
        } else if (conv == 'o' && (fuzz32() & 1)) {
            input[ip++] = '0';
        }
        for (int z = 0; z < ndig; z++) {
            if (conv == 'x' || (conv == 'i' && (fuzz32() & 1)))
                input[ip++] = digits_hex[fuzz32() % 22];
            else
                input[ip++] = digits_dec[fuzz32() % 10];
        }
        input[ip++] = (iter & 1) ? 'Z' : ' ';
        input[ip] = 0;

        int issigned = conversion_is_signed(conv);
        if (qi == 0) {
            if (issigned) SCAN2(input, fmt, d, n);
            else SCAN2(input, fmt, u, n);
        } else if (qi == 1) {
            if (issigned) SCAN2(input, fmt, hh, n);
            else SCAN2(input, fmt, uhh, n);
        } else if (qi == 2) {
            if (issigned) SCAN2(input, fmt, h, n);
            else SCAN2(input, fmt, uh, n);
        } else if (qi == 3) {
            if (issigned) SCAN2(input, fmt, l, n);
            else SCAN2(input, fmt, ul, n);
        } else if (qi == 4) {
            if (issigned) SCAN2(input, fmt, llv, n);
            else SCAN2(input, fmt, ull, n);
        } else {
            SCAN2(input, fmt, z, n);
        }
    }
}

// ---------------------------------------------------------------------------
// Pointer-family tests.
// ---------------------------------------------------------------------------
static void test_pointer_formats(void)
{
    static u8 bytes[80];
    for (int i = 0; i < 80; i++) bytes[i] = (u8)(i * 3 + 1);
    static const unsigned char escsrc[] = "A\\\"\n\0z\x7f\x80";
    static unsigned long bm[2] = {0, 0};
    bm[0] = 0x00000000f0f00ff1UL;
    bm[1] = 0x0000000000000035UL;
    struct resource resmem = {0x1000, 0x10ff, "memres", 0x00100200UL | 0x80000000UL, 0, 0, 0, 0};
    struct resource resio = {0x3f8, 0x3ff, "ioport", 0x00000100UL, 0, 0, 0, 0};
    struct resource resirq = {5, 5, "irq", 0x00000400UL | 2, 0, 0, 0, 0};
    struct resource resdma = {2, 3, "dma", 0x00000800UL, 0, 0, 0, 0};
    struct resource resunknown = {0x10, 0x1f, "unk", 0, 0, 0, 0, 0};
    struct resource resunset = {0x2000, 0x20ff, "unset", 0x00000200UL | 0x20000000UL, 0, 0, 0, 0};
    struct resource resbus = {3, 7, "bus", 0x00001000UL, 0, 0, 0, 0};
    struct range rg = {0x1234, 0x128f};
    unsigned char mac[6] = {0x00,0x11,0x22,0xaa,0xbb,0xcc};
    unsigned char ip4[4] = {192,0,2,129};
    unsigned char ip6[16] = {0x20,0x01,0x0d,0xb8,0,0,0,0,0,0,0,0,0,0,0,1};
    unsigned char ip6zero[16] = {0};
    unsigned char ip6map[16] = {0,0,0,0,0,0,0,0,0,0,0xff,0xff,192,0,2,129};
    unsigned char uuid[16] = {0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15};
    u32 fourcc = 0x34333231U | (1U<<31);
    u64 pa = 0x0000000012345678ULL;
    unsigned long netdev_feat = 0x0123456789abcdefUL;
    unsigned long pgflags = 0x0000000000400007UL;
    unsigned long gfpv = 0x133;
    unsigned long vmav = 0x3f0;
    long long timev = 1700000000LL;
    struct ktimespec64 ts = {1700000000LL, 123456789L};
    struct rtc_time_k rtc = {5,4,3,2,1,123,4,32,0};

    // Key is initially unpublished: fixed ptrval failure string and -EBUSY.
    ulong ho = 0, hr = 0;
    impl_index=0; int ro = oracle_ptr_to_hashval((void *)bytes, &ho);
    impl_index=1; int rr = rust_ptr_to_hashval((void *)bytes, &hr);
    CHECK_INT("ptrhash-unready-ret", __LINE__, ro, rr);
    CHECK_INT("ptrhash-unready-val", __LINE__, (ll)ho, (ll)hr);
    FMTCASE(BUFSZ, "%p|%px|%pK", (void *)bytes, (void *)bytes, (void *)bytes);
    FMTCASE(BUFSZ, "%p|%p", (void *)0, (void *)(long)-2);

    // Fill each object's independent key through its own notifier entry.
    impl_index=0; oracle_fill_ptr_key(0, 0, 0);
    impl_index=1; rust_fill_ptr_key(0, 0, 0);
    CHECK_INT("filled-state", __LINE__, oracle_filled_random_ptr_key, rust_filled_random_ptr_key);
    ho = hr = 0;
    impl_index=0; ro = oracle_ptr_to_hashval((void *)bytes, &ho);
    impl_index=1; rr = rust_ptr_to_hashval((void *)bytes, &hr);
    CHECK_INT("ptrhash-ready-ret", __LINE__, ro, rr);
    CHECK_INT("ptrhash-ready-val", __LINE__, (ll)ho, (ll)hr);

    rust_no_hash_pointers = 0; oracle_no_hash_pointers = 0;
    FMTCASE(BUFSZ, "%p|%p", (void *)bytes, (void *)bm);
    FMTCASE(BUFSZ, "%32p|%-32p|", (void *)bytes, (void *)bytes);
    rust_no_hash_pointers = 1; oracle_no_hash_pointers = 1;
    FMTCASE(BUFSZ, "%p|%p", (void *)bytes, (void *)bm);
    rust_no_hash_pointers = 0; oracle_no_hash_pointers = 0;

    rust_kptr_restrict = 0; oracle_kptr_restrict = 0;
    FMTCASE(BUFSZ, "%pK|%pK", (void *)bytes, (void *)0);
    rust_kptr_restrict = 2; oracle_kptr_restrict = 2;
    FMTCASE(BUFSZ, "%pK|%pK", (void *)bytes, (void *)bm);
    rust_kptr_restrict = 1; oracle_kptr_restrict = 1;
    FMTCASE(BUFSZ, "%pK", (void *)bytes);
    __preempt_count |= 0x0000ff00UL; // softirq count: in_interrupt path
    FMTCASE(BUFSZ, "%pK", (void *)bytes);
    __preempt_count &= ~0x0000ff00UL;
    __preempt_count |= 0x0f000000UL; // hardirq mask
    FMTCASE(BUFSZ, "%pK", (void *)bytes);
    __preempt_count &= ~0x0f000000UL;
    __preempt_count |= 0xf0000000UL; // nmi mask in the separate-resched layout
    FMTCASE(BUFSZ, "%pK", (void *)bytes);
    __preempt_count &= ~0xf0000000UL;
    rust_kptr_restrict = 0; oracle_kptr_restrict = 0;

    FMTCASE(BUFSZ, "%ps|%pS|%pB|%psF|%pSF|%pBF", (void *)0x123, (void *)0x123, (void *)0x123, (void *)0x123, (void *)0x123, (void *)0x123);
    FMTCASE(BUFSZ, "%pSb|%pSRb|%pBb|%psR|%pSR|%pSbx", (void *)0x123, (void *)0x123, (void *)0x123, (void *)0x123, (void *)0x123, (void *)0x123);
    FMTCASE(BUFSZ, "%pr|%pR|%pra|%pRa", &resmem, &resmem, &rg, &rg);
    FMTCASE(BUFSZ, "%pr|%pr|%pr|%pr", &resio, &resirq, &resdma, &resunknown);
    FMTCASE(BUFSZ, "%pR|%pr|%pR", &resunset, &resbus, &resbus);
    FMTCASE(BUFSZ, "%ph|%phC|%phD|%phN", bytes, bytes, bytes, bytes);
    FMTCASE(BUFSZ, "%4ph|%4phC|%4phD|%4phN", bytes, bytes, bytes, bytes);
    FMTCASE(BUFSZ, "%0ph|%70phN", bytes, bytes);
    FMTCASE(BUFSZ, "%32pb|%32pbl|%64pb|%65pbl", bm, bm, bm, bm);
    FMTCASE(BUFSZ, "%0pb|%-1pbl", bm, bm);
    FMTCASE(BUFSZ, "%pm|%pM|%pmR|%pMR|%pmU|%pMU|%pmF|%pMF", mac, mac, mac, mac, mac, mac, mac, mac);
    FMTCASE(BUFSZ, "%pi4|%pI4", ip4, ip4);
    FMTCASE(BUFSZ, "%pi4h|%pi4l|%pi4n|%pi4b|%pI4h", ip4, ip4, ip4, ip4, ip4);
    FMTCASE(BUFSZ, "%pi6|%pI6|%pI6c", ip6, ip6, ip6);
    FMTCASE(BUFSZ, "%pi6|%pI6|%pI6c", ip6zero, ip6zero, ip6zero);
    FMTCASE(BUFSZ, "%pi6|%pI6|%pI6c", ip6map, ip6map, ip6map);
    FMTCASE(BUFSZ, "%*phN|%*pb", 5, bytes, 40, bm);
    unsigned char ip6tie[16] = {0x20,0x01,0,0,0,0,0,1,0,0,0,0,0,0,0,1};
    unsigned char ip6runs[16] = {0,1,0,0,0,0,0,0,0,0,0,2,0,0,0,3};
    FMTCASE(BUFSZ, "%pI6c|%pI6c", ip6tie, ip6runs);
    FMTCASE(BUFSZ, "%pUx|%pU|%pU", uuid, (void *)0, (void *)(long)-22);

    struct sockaddr_in_k sa4;
    memset(&sa4, 0, sizeof(sa4));
    sa4.family = AF_INET;
    sa4.port = 0x5000; // htons(80) on little endian input bytes
    memcpy(&sa4.addr, ip4, 4);
    struct sockaddr_in6_k sa6;
    memset(&sa6, 0, sizeof(sa6));
    sa6.family = AF_INET6;
    sa6.port = 0xbb01; // htons(443)
    memcpy(sa6.addr, ip6map, 16);
    sa6.flowinfo = 0x34120000; // network byte order low 28-bit test value
    sa6.scope_id = 17;
    struct { unsigned short family; } sabad = {99};
    FMTCASE(BUFSZ, "%pIS|%pISp|%pISn|%pISl|%pISb", &sa4, &sa4, &sa4, &sa4, &sa4);
    FMTCASE(BUFSZ, "%pIS|%pISp|%pISpc|%pISpfc|%pISsfcp", &sa6, &sa6, &sa6, &sa6, &sa6);
    FMTCASE(BUFSZ, "%pIS", &sabad);

    FMTCASE(BUFSZ, "%pE|%5pE|%5pEh|%5pEo|%5pEn|%5pEc|%5pEs|%5pEahnops", escsrc, escsrc, escsrc, escsrc, escsrc, escsrc, escsrc, escsrc);
    FMTCASE(BUFSZ, "%0pE|%1pE|%2pEh|%8pEho", escsrc, escsrc, escsrc, escsrc);
    PVACASE("%pV|%pV", "%d:%s:%x", -42, "pva", 0xabcdefU);
    PVACASE("[%20pV|%-20pV]", "%03d", 7);
    PVACASE_SIZE(5, "%pV", "%d:%s", 123, "abcdef");
    PVACASE_SIZE(1, "%pV", "%d", 123);
    PVACASE_SIZE(0, "%pV", "%d", 123);
    FMTCASE(BUFSZ, "%pUb|%pUl|%pUB|%pUL", uuid, uuid, uuid, uuid);
    FMTCASE(BUFSZ, "%pnF|%pNf|%pN", &netdev_feat, &netdev_feat, &netdev_feat);
    FMTCASE(BUFSZ, "%p4ch|%p4cl|%p4cb|%p4cc|%p4chR|%p4cR|%p4x", &fourcc, &fourcc, &fourcc, &fourcc, &fourcc, &fourcc, &fourcc);
    FMTCASE(BUFSZ, "%pa|%pap|%paX", &pa, &pa, &pa);
    FMTCASE(BUFSZ, "%ptT|%ptS|%ptR|%ptX", &timev, &ts, &rtc, &timev);
    FMTCASE(BUFSZ, "%ptRd|%ptRt|%ptRr|%ptRs|%ptRds|%ptRtr", &rtc, &rtc, &rtc, &rtc, &rtc, &rtc);
    FMTCASE(BUFSZ, "%ptSp|%ptTp|%ptS", &ts, &timev, &ts);
    FMTCASE(BUFSZ, "%pGg|%pGv|%pGp", &gfpv, &vmav, &pgflags);
    { unsigned long zv = 0, unknown = 0xdead0000UL; FMTCASE(BUFSZ, "%pGg|%pGv|%pGp|%pGx", &zv, &zv, &zv, &unknown); }
    FMTCASE(BUFSZ, "%pC", (void *)bytes);
    FMTCASE(BUFSZ, "%pe|%pe|%pe", (void *)(long)-1, (void *)(long)-22, (void *)(long)-4095);
    FMTCASE(BUFSZ, "%pe", (void *)bytes);
    FMTCASE(BUFSZ, "%pA", (void *)bytes);
    FMTCASE(BUFSZ, "%pus|%pks|%puS|%pkS", "ustring", "kstring", "ustring", "kstring");
    FMTCASE(BUFSZ, "%pZabc|%p!", (void *)bytes, (void *)bytes);

    // Dentry chain and file dentry layouts.  Root's parent points to itself.
    static struct fake_dentry droot, dmid, dleaf;
    static struct fake_file fil;
    memset(&droot, 0, sizeof(droot)); memset(&dmid, 0, sizeof(dmid)); memset(&dleaf, 0, sizeof(dleaf));
    droot.parent = &droot; droot.name = "rootname";
    dmid.parent = &droot; dmid.name = "mid";
    dleaf.parent = &dmid; dleaf.name = "leaf";
    memset(&fil, 0, sizeof(fil)); fil.dentry = &dleaf;
    FMTCASE(BUFSZ, "%pd|%pd2|%pd3|%pd4|%pD", &dleaf, &dleaf, &dleaf, &dleaf, &fil);
    FMTCASE(BUFSZ, "%.4pd3|%.2pd", &dleaf, &dleaf);
    FMTCASE(BUFSZ, "%20pd3|%-20pd3", &dleaf, &dleaf);

    FMTCASE(BUFSZ, "%pfw|%pfwf|%pfwP", &fw_leaf, &fw_leaf, &fw_leaf);
    FMTCASE(BUFSZ, "%20pfw|%-20pfw|%pfx", &fw_leaf, &fw_leaf, &fw_leaf);
    FMTCASE(BUFSZ, "%pfw", &fw_root);
    FMTCASE(BUFSZ, "%pOF|%pC|%pg", (void *)bytes, (void *)bytes, (void *)bytes);

    // Weak debug mode chooses the unkeyed hash_long composition.  Restore it.
    oracle_debug_boot_weak_hash = 1; rust_debug_boot_weak_hash = 1;
    FMTCASE(BUFSZ, "%p|%p", (void *)bytes, (void *)bm);
    oracle_debug_boot_weak_hash = 0; rust_debug_boot_weak_hash = 0;
}

static void test_init_and_policy(void)
{
    struct { int oracle, rust; } modes[] = {
        {0,0}, {1,1}, {2,2}, {0,0}
    };
    (void)modes;
    char a1[]="auto", a2[]="auto";
    char n1[]="never", n2[]="never";
    char w1[]="always", w2[]="always";
    char u1[]="strange", u2[]="strange";
    impl_index=0; int ro = oracle_hash_mode_parse(a1);
    impl_index=1; int rr = rust_hash_mode_parse(a2);
    CHECK_INT("hashparse-ret", __LINE__, ro, rr);
    CHECK_INT("hashparse-mode-auto", __LINE__, oracle_hash_pointers_mode, rust_hash_pointers_mode);
    CHECK_INT("hashparse-nohash-auto", __LINE__, oracle_no_hash_pointers, rust_no_hash_pointers);
    impl_index=0; oracle_hash_mode_parse(n1);
    impl_index=1; rust_hash_mode_parse(n2);
    CHECK_INT("hashparse-mode-never", __LINE__, oracle_hash_pointers_mode, rust_hash_pointers_mode);
    CHECK_INT("hashparse-nohash-never", __LINE__, oracle_no_hash_pointers, rust_no_hash_pointers);
    impl_index=0; oracle_hash_mode_parse(w1);
    impl_index=1; rust_hash_mode_parse(w2);
    CHECK_INT("hashparse-mode-always", __LINE__, oracle_hash_pointers_mode, rust_hash_pointers_mode);
    CHECK_INT("hashparse-nohash-always", __LINE__, oracle_no_hash_pointers, rust_no_hash_pointers);
    impl_index=0; oracle_hash_mode_parse(u1);
    impl_index=1; rust_hash_mode_parse(u2);
    CHECK_INT("hashparse-mode-unknown", __LINE__, oracle_hash_pointers_mode, rust_hash_pointers_mode);
    CHECK_INT("hashparse-nohash-unknown", __LINE__, oracle_no_hash_pointers, rust_no_hash_pointers);
    impl_index=0; oracle_hash_mode_parse(0);
    impl_index=1; rust_hash_mode_parse(0);
    CHECK_INT("hashparse-mode-null", __LINE__, oracle_hash_pointers_mode, rust_hash_pointers_mode);

    impl_index=0; ro = oracle_no_hash_enable(0);
    impl_index=1; rr = rust_no_hash_enable(0);
    CHECK_INT("nohashparam-ret", __LINE__, ro, rr);
    CHECK_INT("nohashparam-state", __LINE__, oracle_no_hash_pointers, rust_no_hash_pointers);
    CHECK_INT("nohashparam-mode", __LINE__, oracle_hash_pointers_mode, rust_hash_pointers_mode);

    oracle_debug_boot_weak_hash = 0; rust_debug_boot_weak_hash = 0;
    impl_index=0; ro = oracle_debug_weak_enable(0);
    impl_index=1; rr = rust_debug_weak_enable(0);
    CHECK_INT("weakparam-ret", __LINE__, ro, rr);
    CHECK_INT("weakparam-state", __LINE__, oracle_debug_boot_weak_hash, rust_debug_boot_weak_hash);
    oracle_debug_boot_weak_hash = 0; rust_debug_boot_weak_hash = 0;

    rust_no_hash_pointers = 0; oracle_no_hash_pointers = 0;
    oracle_hash_pointers_mode = 0; rust_hash_pointers_mode = 0;
    impl_index=0; oracle_hash_pointers_finalize(true);
    impl_index=1; rust_hash_pointers_finalize(true);
    CHECK_INT("finalize-auto-debug", __LINE__, oracle_no_hash_pointers, rust_no_hash_pointers);
    oracle_hash_pointers_mode = 1; rust_hash_pointers_mode = 1;
    impl_index=0; oracle_hash_pointers_finalize(true);
    impl_index=1; rust_hash_pointers_finalize(true);
    CHECK_INT("finalize-always", __LINE__, oracle_no_hash_pointers, rust_no_hash_pointers);
    oracle_hash_pointers_mode = 2; rust_hash_pointers_mode = 2;
    impl_index=0; oracle_hash_pointers_finalize(false);
    impl_index=1; rust_hash_pointers_finalize(false);
    CHECK_INT("finalize-never", __LINE__, oracle_no_hash_pointers, rust_no_hash_pointers);
    rust_no_hash_pointers = 0; oracle_no_hash_pointers = 0;
    oracle_hash_pointers_mode = 0; rust_hash_pointers_mode = 0;

    // The notifier init entry is in .init.text but remains callable in this
    // host validation environment.  execute_with_initialized_rng invokes the
    // callback deterministically.
    impl_index=0; ro = oracle_init_hashval();
    impl_index=1; rr = rust_init_hashval();
    CHECK_INT("init-ret", __LINE__, ro, rr);
}

static void compare_extern_counts(void)
{
    static const char *names[XC_MAX] = {
        "printk", "rng", "fill", "rngexec", "parse_radix", "parse_limit",
        "find_bit", "find_zero", "complement", "symbol", "escape", "time64",
        "fwn_name", "fwn_prefix", "fwn_parents", "fwn_nth", "fwn_put",
        "rustfmt", "preempt_sched"
    };
    for (int i = 0; i < XC_MAX; i++) {
        checks++;
        if (verbose_transcript)
            fprintf(stdout, "check=%llu extern-count %s oracle=%lu rust=%lu\n", checks, names[i], xcounts[0][i], xcounts[1][i]);
        if (xcounts[0][i] != xcounts[1][i]) {
            failures++;
            if (failures <= 120)
                fprintf(stderr, "FAIL extern-count %s oracle=%lu rust=%lu\n",
                        names[i], xcounts[0][i], xcounts[1][i]);
        }
    }
}

int main(void)
{
    verbose_transcript = getenv("VSPRINTF_DIFF_VERBOSE") != NULL;
    fw_root.suppliers.next = fw_root.suppliers.prev = &fw_root.suppliers;
    fw_root.consumers.next = fw_root.consumers.prev = &fw_root.consumers;
    fw_mid = fw_root;
    fw_leaf = fw_root;

    test_integer_string_formats();
    test_num_to_str_and_simple_parsers();
    test_scanf();
    test_printf_integer_fuzz();
    test_scanf_fuzz();
    test_pointer_formats();
    test_init_and_policy();
    compare_extern_counts();

    fprintf(stdout, "VSPRINTF_DIFFERENTIAL checks=%llu failures=%llu\n", checks, failures);
    return failures ? 1 : 0;
}
