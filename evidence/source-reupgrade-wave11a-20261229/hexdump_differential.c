// Differential host harness: pristine C oracle hexdump.o vs genuine Rust port.
// Validation-only tooling; neither the harness nor the renamed oracle
// participates in the kernel build.  Both objects link against the same
// harness-provided _ctype/_printk and the same libc snprintf, so any
// divergence in arguments, control flow, or memory behavior appears as a
// byte difference in the compared results.
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

// Exact upstream lib/ctype.c table.  Bit values: _U=0x01, _L=0x02, _D=0x04,
// _C=0x08, _P=0x10, _S=0x20, _X=0x40, _SP=0x80.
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
_L,_L,_L,_L,_L,_L,_L,_P,_L,_L,_L,_L,_L,_L,_L,_L};

// The kernel objects under test are compiled without SSE and do not set al
// for variadic calls, which glibc's vectorized printf family depends on.
// This harness therefore interposes its own snprintf implementing exactly
// the format subset upstream hexdump uses: %s, %p, and hexadecimal integer
// conversions with width/precision.  Both objects under test share this
// implementation, so any input divergence appears as an output byte
// difference.  Integer-class va_arg reads are unaffected by the caller's al
// because integer argument registers are always saved in the prologue.
static int shim_emit(char *buf, size_t size, size_t *written, char c)
{
    if (*written + 1 < size)
        buf[*written] = c;
    (*written)++;
    return 0;
}

static int shim_vsnprintf(char *buf, size_t size, const char *fmt, va_list ap)
{
    size_t w = 0;
    for (const char *p = fmt; *p; p++) {
        if (*p != '%') {
            shim_emit(buf, size, &w, *p);
            continue;
        }
        p++;
        if (*p == '%') {
            shim_emit(buf, size, &w, '%');
            continue;
        }
        // parse width
        int width = 0;
        int precision = -1;
        while (*p >= '0' && *p <= '9') {
            width = width * 10 + (*p - '0');
            p++;
        }
        if (*p == '.') {
            p++;
            precision = 0;
            while (*p >= '0' && *p <= '9') {
                precision = precision * 10 + (*p - '0');
                p++;
            }
        }
        int longs = 0;
        while (*p == 'l') {
            longs++;
            p++;
        }
        switch (*p) {
        case 's': {
            const char *s = va_arg(ap, const char *);
            size_t len = strlen(s);
            int pad = width > (int)len ? width - (int)len : 0;
            for (int i = 0; i < pad; i++)
                shim_emit(buf, size, &w, ' ');
            for (const char *q = s; *q; q++)
                shim_emit(buf, size, &w, *q);
            break;
        }
        case 'p': {
            void *ptr = va_arg(ap, void *);
            unsigned long long v = (unsigned long long)(uintptr_t)ptr;
            char tmp[24];
            int n = 0;
            tmp[n++] = '0';
            tmp[n++] = 'x';
            if (!v) {
                tmp[n++] = '0';
            } else {
                char digits[16];
                int nd = 0;
                while (v) {
                    digits[nd++] = "0123456789abcdef"[v & 0xf];
                    v >>= 4;
                }
                while (nd)
                    tmp[n++] = digits[--nd];
            }
            for (int i = 0; i < n; i++)
                shim_emit(buf, size, &w, tmp[i]);
            break;
        }
        case 'x':
        case 'd':
        case 'u': {
            unsigned long long v;
            if (*p == 'd') {
                long long sv;
                if (longs >= 2)
                    sv = va_arg(ap, long long);
                else if (longs == 1)
                    sv = va_arg(ap, long);
                else
                    sv = va_arg(ap, int);
                v = (unsigned long long)sv;
            } else {
                if (longs >= 2)
                    v = va_arg(ap, unsigned long long);
                else if (longs == 1)
                    v = va_arg(ap, unsigned long);
                else
                    v = va_arg(ap, unsigned int);
            }
            if (*p != 'd' && longs == 0)
                v &= 0xffffffffu;
            if (*p == 'd' && longs == 0)
                v &= 0xffffffffu;
            char digits[32];
            int nd = 0;
            int neg = 0;
            if (*p == 'd') {
                long long sv = (long long)v;
                if (longs == 0)
                    sv = (int)v;
                if (sv < 0) {
                    neg = 1;
                    v = (unsigned long long)(-sv);
                }
            }
            if (!v) {
                digits[nd++] = '0';
            } else {
                while (v) {
                    if (*p == 'x')
                        digits[nd++] = "0123456789abcdef"[v & 0xf];
                    else
                        digits[nd++] = (char)('0' + (v % 10));
                    if (*p == 'x')
                        v >>= 4;
                    else
                        v /= 10;
                }
            }
            // precision: minimum digit count, zero padded
            while (precision >= 0 && nd < precision)
                digits[nd++] = '0';
            int total = nd + neg;
            int pad = width > total ? width - total : 0;
            for (int i = 0; i < pad; i++)
                shim_emit(buf, size, &w, ' ');
            if (neg)
                shim_emit(buf, size, &w, '-');
            while (nd)
                shim_emit(buf, size, &w, digits[--nd]);
            break;
        }
        case 'c': {
            int c = va_arg(ap, int);
            shim_emit(buf, size, &w, (char)c);
            break;
        }
        default:
            // unknown conversion: emit nothing for it, matching neither
            // implementation is irrelevant because the format strings used
            // by the objects under test never reach this case
            shim_emit(buf, size, &w, '?');
            break;
        }
    }
    if (size)
        buf[w < size ? w : size - 1] = '\0';
    return (int)w;
}

// snprintf itself is the assembly trampoline in variadic_trampoline.S,
// which realigns the kernel-alignment stack and zeroes al before entering
// this implementation.
int snprintf_impl(char *buf, size_t size, const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    int n = shim_vsnprintf(buf, size, fmt, ap);
    va_end(ap);
    return n;
}

// Captured printk output, reset between the oracle and rust runs of each
// scenario.
static char printk_log[1 << 16];
static size_t printk_pos;

// _printk itself is the assembly trampoline in variadic_trampoline.S.
int _printk_impl(const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    // format through the shim into the capture buffer: the objects share
    // this exact formatting engine, and integer-class va_arg reads do not
    // depend on the caller's al
    int n = shim_vsnprintf(printk_log + printk_pos, sizeof(printk_log) - printk_pos, fmt, ap);
    va_end(ap);
    if (n > 0)
        printk_pos += (size_t)n;
    return n;
}

// rust port symbols
extern const unsigned char hex_asc[17];
extern const unsigned char hex_asc_upper[17];
extern int hex_to_bin(char ch);
extern int hex2bin(uint8_t *dst, const char *src, size_t count);
extern void bin2hex(char *dst, const void *src, size_t count);
extern int hex_dump_to_buffer(const void *buf, size_t len, int rowsize, int groupsize,
                              char *linebuf, size_t linebuflen, bool ascii);
extern void print_hex_dump(const char *level, const char *prefix_str, int prefix_type,
                           int rowsize, int groupsize, const void *buf, size_t len, bool ascii);

// oracle symbols (renamed by objcopy)
extern const unsigned char hex_asc_oracle[17];
extern const unsigned char hex_asc_upper_oracle[17];
extern int hex_to_bin_oracle(char ch);
extern int hex2bin_oracle(uint8_t *dst, const char *src, size_t count);
extern void bin2hex_oracle(char *dst, const void *src, size_t count);
extern int hex_dump_to_buffer_oracle(const void *buf, size_t len, int rowsize, int groupsize,
                                     char *linebuf, size_t linebuflen, bool ascii);
extern void print_hex_dump_oracle(const char *level, const char *prefix_str, int prefix_type,
                                  int rowsize, int groupsize, const void *buf, size_t len, bool ascii);

static unsigned long long checks;
static unsigned long long failures;

static void report(const char *what, unsigned long long a, unsigned long long b)
{
    failures++;
    if (failures < 30)
        printf("FAIL %s: oracle=%llu rust=%llu\n", what, a, b);
}

static void check_int(const char *what, long long oracle, long long rust)
{
    checks++;
    if (oracle != rust)
        report(what, (unsigned long long)oracle, (unsigned long long)rust);
}

static void check_mem(const char *what, const void *oracle, const void *rust, size_t n)
{
    checks++;
    if (memcmp(oracle, rust, n) != 0) {
        failures++;
        if (failures < 30) {
            printf("FAIL %s: memory differs at", what);
            const unsigned char *a = oracle, *b = rust;
            for (size_t i = 0; i < n; i++)
                if (a[i] != b[i])
                    printf(" %zu(%02x!=%02x)", i, a[i], b[i]);
            printf("\n");
        }
    }
}

// deterministic input material
static uint8_t databuf[4096];
static char asciibuf[4096];

static void fill_data(void)
{
    uint32_t x = 0x12345678u;
    for (size_t i = 0; i < sizeof(databuf); i++) {
        x = x * 1664525u + 1013904223u;
        databuf[i] = (uint8_t)(x >> 24);
    }
    for (size_t i = 0; i < sizeof(asciibuf); i++)
        asciibuf[i] = (char)((i * 37 + 11) & 0xff);
}

int main(void)
{
    fill_data();

    // 1. exported ascii tables
    check_mem("hex_asc table", hex_asc_oracle, hex_asc, 17);
    check_mem("hex_asc_upper table", hex_asc_upper_oracle, hex_asc_upper, 17);

    // 2. hex_to_bin over all char values, including sign-extended chars
    for (int c = -128; c < 256; c++) {
        char name[64];
        snprintf(name, sizeof(name), "hex_to_bin(%d)", c);
        check_int(name, hex_to_bin_oracle((char)c), hex_to_bin((char)c));
    }

    // 3. hex2bin over all 256x256 byte pairs plus count matrix
    {
        char src[2];
        uint8_t d_o[8], d_r[8];
        for (int hi = 0; hi < 256; hi++) {
            for (int lo = 0; lo < 256; lo++) {
                src[0] = (char)hi;
                src[1] = (char)lo;
                memset(d_o, 0xaa, sizeof(d_o));
                memset(d_r, 0xaa, sizeof(d_r));
                int r_o = hex2bin_oracle(d_o, src, 1);
                int r_r = hex2bin(d_r, src, 1);
                checks++;
                if (r_o != r_r || memcmp(d_o, d_r, sizeof(d_o)) != 0) {
                    failures++;
                    if (failures < 30)
                        printf("FAIL hex2bin(%02x%02x): ret %d/%d byte %02x/%02x\n",
                               hi, lo, r_o, r_r, d_o[0], d_r[0]);
                }
            }
        }
        // multi-byte counts with valid input
        static const char *hexstr = "0123456789abcdefABCDEFfeDCBA9876543210";
        for (size_t count = 1; count <= 16; count++) {
            memset(d_o, 0xaa, sizeof(d_o));
            memset(d_r, 0xaa, sizeof(d_r));
            check_int("hex2bin count ret", hex2bin_oracle(d_o, hexstr, count), hex2bin(d_r, hexstr, count));
            check_mem("hex2bin count bytes", d_o, d_r, sizeof(d_o));
        }
    }

    // 4. bin2hex lengths 0..64 over structured and pseudo-random data
    for (size_t len = 0; len <= 64; len++) {
        char o[200], r[200];
        memset(o, 0x55, sizeof(o));
        memset(r, 0x55, sizeof(r));
        bin2hex_oracle(o, databuf, len);
        bin2hex(r, databuf, len);
        check_mem("bin2hex data", o, r, sizeof(o));
        memset(o, 0x55, sizeof(o));
        memset(r, 0x55, sizeof(r));
        bin2hex_oracle(o, asciibuf + 64, len);
        bin2hex(r, asciibuf + 64, len);
        check_mem("bin2hex ascii", o, r, sizeof(o));
    }

    // 5. hex_dump_to_buffer matrix: rowsize x groupsize x ascii x len x linebuflen
    {
        static const int rowsizes[] = { 1, 2, 4, 8, 16, 32, 64 };
        static const int groupsizes[] = { 1, 2, 4, 8 };
        static const size_t lens[] = { 0, 1, 2, 3, 7, 8, 9, 15, 16, 17, 31, 32, 33, 40 };
        static const size_t lblens[] = { 0, 1, 2, 5, 10, 50, 51, 52, 76, 77, 78, 100, 131, 200 };
        char o[256], r[256];
        for (size_t ri = 0; ri < sizeof(rowsizes) / sizeof(rowsizes[0]); ri++)
            for (size_t gi = 0; gi < sizeof(groupsizes) / sizeof(groupsizes[0]); gi++)
                for (int ascii = 0; ascii <= 1; ascii++)
                    for (size_t li = 0; li < sizeof(lens) / sizeof(lens[0]); li++)
                        for (size_t bi = 0; bi < sizeof(lblens) / sizeof(lblens[0]); bi++) {
                            memset(o, 0x3c, sizeof(o));
                            memset(r, 0x3c, sizeof(r));
                            int r_o = hex_dump_to_buffer_oracle(databuf + 3, lens[li], rowsizes[ri],
                                                                groupsizes[gi], o, lblens[bi] <= 200 ? lblens[bi] : 200, ascii);
                            int r_r = hex_dump_to_buffer(databuf + 3, lens[li], rowsizes[ri],
                                                         groupsizes[gi], r, lblens[bi] <= 200 ? lblens[bi] : 200, ascii);
                            // compare the return value and the full capture
                            // buffer (sentinel-prefilled, so any overwrite or
                            // missing-write difference appears in all cases)
                            check_int("hex_dump ret", r_o, r_r);
                            check_mem("hex_dump buf", o, r, sizeof(o));
                        }
    }

    // 6. print_hex_dump matrix with captured printk output
    {
        static const int rowsizes[] = { 16, 32, 8 };
        static const int groupsizes[] = { 1, 2, 4, 8 };
        static const int ptypes[] = { 0, 1, 2 }; // none, offset=1? see below
        static const size_t lens[] = { 0, 1, 7, 16, 17, 32, 33, 64, 100 };
        // upstream constants: DUMP_PREFIX_NONE=3? actually: ADDRESS=0? use raw ints:
        // DUMP_PREFIX_NONE=0? The upstream enum: DUMP_PREFIX_NONE is default
        // switch case.  Use 1 (ADDRESS) and 2 (OFFSET) plus 0/other for default.
        (void)ptypes;
        static const int pts[] = { 1, 2, 0, 99 };
        for (size_t pi = 0; pi < sizeof(pts) / sizeof(pts[0]); pi++)
            for (size_t ri = 0; ri < sizeof(rowsizes) / sizeof(rowsizes[0]); ri++)
                for (size_t gi = 0; gi < sizeof(groupsizes) / sizeof(groupsizes[0]); gi++)
                    for (int ascii = 0; ascii <= 1; ascii++)
                        for (size_t li = 0; li < sizeof(lens) / sizeof(lens[0]); li++) {
                            printk_pos = 0;
                            print_hex_dump_oracle("KDBG", "PFX ", pts[pi], rowsizes[ri], groupsizes[gi],
                                                  databuf, lens[li], ascii);
                            size_t len_o = printk_pos;
                            printk_pos = 0;
                            print_hex_dump("KDBG", "PFX ", pts[pi], rowsizes[ri], groupsizes[gi],
                                           databuf, lens[li], ascii);
                            size_t len_r = printk_pos;
                            checks++;
                            if (len_o != len_r) {
                                failures++;
                                if (failures < 30)
                                    printf("FAIL print_hex_dump len %zu/%zu pt%d rs%d gs%d a%d l%zu\n",
                                           len_o, len_r, pts[pi], rowsizes[ri], groupsizes[gi], ascii, lens[li]);
                                continue;
                            }
                            // re-run oracle capturing into a compare buffer
                            // (the rust output is currently in the log start)
                            static char cmp[1 << 16];
                            memcpy(cmp, printk_log, len_r);
                            printk_pos = 0;
                            print_hex_dump_oracle("KDBG", "PFX ", pts[pi], rowsizes[ri], groupsizes[gi],
                                                  databuf, lens[li], ascii);
                            check_mem("print_hex_dump out", printk_log, cmp, len_r);
                        }
    }

    printf("hexdump differential: %llu checks, %llu failures\n", checks, failures);
    return failures ? 1 : 0;
}
