// Differential host harness: pristine C oracle kfifo.o vs genuine Rust port.
// Validation-only tooling; neither the harness nor the renamed oracle
// participates in the kernel build.  Both objects share harness-provided
// allocation, user-copy, and memory-model externs, so divergences in the
// wraparound arithmetic, partial-failure arithmetic, record accounting, or
// scatterlist composition appear as byte differences in compared state.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct __kfifo {
    unsigned int in, out, mask, esize;
    void *data;
};

struct scatterlist {
    unsigned long page_link;
    unsigned int offset;
    unsigned int length;
    uint64_t dma_address;
    unsigned int dma_length;
    unsigned int harness_pad;
};

// ---- harness-provided kernel externs, shared by both objects under test ----

// memory-model variables: chosen so the virt composition exercises real
// arithmetic; both objects read the same storage
unsigned long phys_base = 0x100000000ul;
unsigned long page_offset_base = 0xffff888000000000ul;
unsigned long vmemmap_base = 0xffffea0000000000ul;

// allocation with failure injection and argument capture
static int kmalloc_fail;
static size_t kmalloc_last_size;
static unsigned int kmalloc_last_flags;
static int kmalloc_last_node;
static unsigned long long kmalloc_calls;

void *__kmalloc_node_noprof(size_t size, unsigned int flags, int node)
{
    kmalloc_last_size = size;
    kmalloc_last_flags = flags;
    kmalloc_last_node = node;
    kmalloc_calls++;
    if (kmalloc_fail)
        return (void *)0;
    // zero-fill like the harness control surface, deterministic for both
    void *p = malloc(size ? size : 1);
    if (p)
        memset(p, 0, size ? size : 1);
    return p;
}

void kfree(const void *p)
{
    free((void *)p);
}

// user copies with partial-failure injection: copy fail_after bytes of the
// requested length and report the remainder uncopied, exactly upstream's
// contract.  fail_after < 0 means copy everything.
static long copy_in_fail_after = -1;
static long copy_out_fail_after = -1;

unsigned long _copy_from_user(void *to, const void *from, unsigned long n)
{
    long k = copy_in_fail_after;
    if (k < 0 || (unsigned long)k > n)
        k = (long)n;
    memcpy(to, from, (size_t)k);
    return n - (unsigned long)k;
}

unsigned long _copy_to_user(void *to, const void *from, unsigned long n)
{
    long k = copy_out_fail_after;
    if (k < 0 || (unsigned long)k > n)
        k = (long)n;
    memcpy(to, from, (size_t)k);
    return n - (unsigned long)k;
}

// ---- objects under test ----

#define KFIFO_API(prefix)                                                       \
    extern int prefix##__kfifo_alloc_node(struct __kfifo *fifo, unsigned int size, \
                                          size_t esize, unsigned int gfp, int node); \
    extern void prefix##__kfifo_free(struct __kfifo *fifo);                     \
    extern int prefix##__kfifo_init(struct __kfifo *fifo, void *buffer,         \
                                    unsigned int size, size_t esize);           \
    extern unsigned int prefix##__kfifo_in(struct __kfifo *fifo, const void *buf, \
                                           unsigned int len);                   \
    extern unsigned int prefix##__kfifo_out_peek(struct __kfifo *fifo, void *buf, \
                                                 unsigned int len);             \
    extern unsigned int prefix##__kfifo_out_linear(struct __kfifo *fifo,        \
                                                   unsigned int *tail, unsigned int n); \
    extern unsigned int prefix##__kfifo_out(struct __kfifo *fifo, void *buf,    \
                                            unsigned int len);                  \
    extern int prefix##__kfifo_from_user(struct __kfifo *fifo, const void *from, \
                                         unsigned long len, unsigned int *copied); \
    extern int prefix##__kfifo_to_user(struct __kfifo *fifo, void *to,          \
                                       unsigned long len, unsigned int *copied); \
    extern unsigned int prefix##__kfifo_dma_in_prepare(struct __kfifo *fifo,    \
                                                       struct scatterlist *sgl, int nents, \
                                                       unsigned int len, uint64_t dma); \
    extern unsigned int prefix##__kfifo_dma_out_prepare(struct __kfifo *fifo,   \
                                                        struct scatterlist *sgl, int nents, \
                                                        unsigned int len, uint64_t dma); \
    extern unsigned int prefix##__kfifo_max_r(unsigned int len, size_t recsize); \
    extern unsigned int prefix##__kfifo_len_r(struct __kfifo *fifo, size_t recsize); \
    extern unsigned int prefix##__kfifo_in_r(struct __kfifo *fifo, const void *buf, \
                                             unsigned int len, size_t recsize); \
    extern unsigned int prefix##__kfifo_out_peek_r(struct __kfifo *fifo, void *buf, \
                                                   unsigned int len, size_t recsize); \
    extern unsigned int prefix##__kfifo_out_linear_r(struct __kfifo *fifo,      \
                                                     unsigned int *tail, unsigned int n, \
                                                     size_t recsize);           \
    extern unsigned int prefix##__kfifo_out_r(struct __kfifo *fifo, void *buf,  \
                                              unsigned int len, size_t recsize); \
    extern void prefix##__kfifo_skip_r(struct __kfifo *fifo, size_t recsize);   \
    extern int prefix##__kfifo_from_user_r(struct __kfifo *fifo, const void *from, \
                                           unsigned long len, unsigned int *copied, \
                                           size_t recsize);                     \
    extern int prefix##__kfifo_to_user_r(struct __kfifo *fifo, void *to,        \
                                         unsigned long len, unsigned int *copied, \
                                         size_t recsize);                       \
    extern unsigned int prefix##__kfifo_dma_in_prepare_r(struct __kfifo *fifo,  \
                                                         struct scatterlist *sgl, int nents, \
                                                         unsigned int len, size_t recsize, \
                                                         uint64_t dma);         \
    extern void prefix##__kfifo_dma_in_finish_r(struct __kfifo *fifo,           \
                                                unsigned int len, size_t recsize); \
    extern unsigned int prefix##__kfifo_dma_out_prepare_r(struct __kfifo *fifo, \
                                                          struct scatterlist *sgl, int nents, \
                                                          unsigned int len, size_t recsize, \
                                                          uint64_t dma)

// the rust port exports plain names; the oracle was renamed with an
// objcopy suffix that ends in an underscore-free token, so paste explicitly
KFIFO_API();
KFIFO_API(oracle_);

static unsigned long long checks;
static unsigned long long failures;

static void check_int(const char *what, long long oracle, long long rust)
{
    checks++;
    if (oracle != rust) {
        failures++;
        if (failures < 40)
            printf("FAIL %s: oracle=%lld rust=%lld\n", what, oracle, rust);
    }
}

static void check_mem(const char *what, const void *oracle, const void *rust, size_t n)
{
    checks++;
    if (memcmp(oracle, rust, n) != 0) {
        failures++;
        if (failures < 40) {
            const unsigned char *a = oracle, *b = rust;
            printf("FAIL %s: memory differs:", what);
            int shown = 0;
            for (size_t i = 0; i < n && shown < 8; i++)
                if (a[i] != b[i]) {
                    printf(" [%zu]%02x!=%02x", i, a[i], b[i]);
                    shown++;
                }
            printf("\n");
        }
    }
}

// compare two fifo control blocks byte for byte except the data pointer
// value itself (allocation addresses differ between the two objects)
static void check_fifo(const char *what, const struct __kfifo *o, const struct __kfifo *r, int compare_data_ptr)
{
    checks++;
    int bad = 0;
    if (o->in != r->in || o->out != r->out || o->mask != r->mask || o->esize != r->esize)
        bad = 1;
    if (compare_data_ptr && ((o->data == (void *)0) != (r->data == (void *)0)))
        bad = 1;
    if (bad) {
        failures++;
        if (failures < 40)
            printf("FAIL %s: fifo {in %u/%u out %u/%u mask %x/%x esize %u/%u}\n",
                   what, o->in, r->in, o->out, r->out, o->mask, r->mask, o->esize, r->esize);
    }
}

static uint8_t srcdata[8192];


static void fill_data(void)
{
    uint32_t x = 0xabcdef01u;
    for (size_t i = 0; i < sizeof(srcdata); i++) {
        x = x * 1664525u + 1013904223u;
        srcdata[i] = (uint8_t)(x >> 24);
    }
}

// compare scatterlist entries excluding the address-composed page_link and
// offset fields: those depend on the fifo data allocation address, which
// legitimately differs between the two objects because the harness malloc
// returns distinct storage.  The page_link/offset composition itself is
// validated byte-exactly in section 8 through synthetic identical data
// addresses; the length/dma fields compared here carry the record-mode
// logic this section exercises.
static void check_sg_fields(const char *what, const struct scatterlist *o,
                            const struct scatterlist *r, size_t nents)
{
    checks++;
    int bad = 0;
    for (size_t i = 0; i < nents; i++) {
        if (o[i].length != r[i].length ||
            o[i].dma_address != r[i].dma_address ||
            o[i].dma_length != r[i].dma_length)
            bad = 1;
    }
    if (bad) {
        failures++;
        if (failures < 40)
            printf("FAIL %s: sg length/dma fields differ\n", what);
    }
}

int main(void)
{
    fill_data();

    // 1. allocation matrix: sizes crossing power-of-two boundaries and the
    //    u32 wrap cases, element sizes, overflow multiplication, failure
    //    injection
    {
        static const unsigned int sizes[] = {
            0, 1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 31, 32, 33, 100, 1024,
            0x7fffffffu, 0x80000000u, 0x80000001u, 0xfffffff0u, 0xffffffffu
        };
        static const size_t esizes[] = { 1, 2, 4, 8, 3 };
        for (size_t si = 0; si < sizeof(sizes) / sizeof(sizes[0]); si++) {
            for (size_t ei = 0; ei < sizeof(esizes) / sizeof(esizes[0]); ei++) {
                for (int fail = 0; fail <= 1; fail++) {
                    // huge allocations are failed deterministically by the
                    // harness so the machine does not actually allocate
                    size_t rounded_worst = (size_t)sizes[si] * esizes[ei];
                    if (sizes[si] >= 0x10000u && !fail)
                        continue; // large sizes covered under fail=1 injection
                    (void)rounded_worst;
                    struct __kfifo fo, fr;
                    memset(&fo, 0xcc, sizeof(fo));
                    memset(&fr, 0xcc, sizeof(fr));
                    kmalloc_fail = fail;
                    int ro = oracle___kfifo_alloc_node(&fo, sizes[si], esizes[ei], 0xcc0, 7);
                    size_t asz_o = kmalloc_last_size;
                    unsigned int afl_o = kmalloc_last_flags;
                    int anode_o = kmalloc_last_node;
                    kmalloc_fail = fail;
                    int rr = __kfifo_alloc_node(&fr, sizes[si], esizes[ei], 0xcc0, 7);
                    check_int("alloc ret", ro, rr);
                    check_int("alloc kmalloc size", (long long)asz_o, (long long)kmalloc_last_size);
                    check_int("alloc kmalloc flags", afl_o, kmalloc_last_flags);
                    check_int("alloc kmalloc node", anode_o, kmalloc_last_node);
                    check_fifo("alloc fifo", &fo, &fr, 1);
                    if (!ro && fo.data) {
                        // successful small allocation: byte-identical mask
                        // behavior; free both
                        oracle___kfifo_free(&fo);
                        __kfifo_free(&fr);
                        check_fifo("free fifo", &fo, &fr, 1);
                    }
                }
            }
        }
        // multiplication overflow compositions: large esize with small size
        static const struct {
            unsigned int size;
            size_t esize;
        } ovcases[] = {
            { 4, 0x4000000000000001ul }, { 8, 0x2000000000000000ul },
            { 2, 0x8000000000000000ul }, { 4, 0xfffffffffffffffful },
            { 16, 0x1000000000000000ul },
        };
        for (size_t i = 0; i < sizeof(ovcases) / sizeof(ovcases[0]); i++) {
            struct __kfifo fo, fr;
            memset(&fo, 0xcc, sizeof(fo));
            memset(&fr, 0xcc, sizeof(fr));
            kmalloc_fail = 0;
            int ro = oracle___kfifo_alloc_node(&fo, ovcases[i].size, ovcases[i].esize, 0, -1);
            int rr = __kfifo_alloc_node(&fr, ovcases[i].size, ovcases[i].esize, 0, -1);
            check_int("alloc ovf ret", ro, rr);
            check_fifo("alloc ovf fifo", &fo, &fr, 1);
            if (!ro && fo.data) {
                oracle___kfifo_free(&fo);
                __kfifo_free(&fr);
            }
        }
    }

    // 2. init matrix over caller storage: size/esize division compositions,
    //    power-of-two rounding down, error paths
    {
        static const unsigned int sizes[] = { 0, 1, 2, 3, 4, 5, 7, 8, 9, 16, 17, 100, 1024, 0xffffffffu };
        static const size_t esizes[] = { 1, 2, 3, 4, 8, 16 };
        static uint8_t backing[2048];
        for (size_t si = 0; si < sizeof(sizes) / sizeof(sizes[0]); si++) {
            for (size_t ei = 0; ei < sizeof(esizes) / sizeof(esizes[0]); ei++) {
                // upstream init performs no memory access through the
                // buffer pointer, so every size is a valid test input for
                // the division and rounding arithmetic
                struct __kfifo fo, fr;
                memset(&fo, 0xcc, sizeof(fo));
                memset(&fr, 0xcc, sizeof(fr));
                int ro = oracle___kfifo_init(&fo, backing, sizes[si], esizes[ei]);
                int rr = __kfifo_init(&fr, backing, sizes[si], esizes[ei]);
                check_int("init ret", ro, rr);
                check_fifo("init fifo", &fo, &fr, 1);
            }
        }
    }

    // 3. byte-fifo operational sequences with wraparound: scripted in/out
    //    operations compared after every step, including data memory image
    {
        for (size_t esize = 1; esize <= 4; esize *= 2) {
            for (unsigned int log2size = 3; log2size <= 7; log2size++) {
                unsigned int size = 1u << log2size;
                struct __kfifo fo, fr;
                memset(&fo, 0, sizeof(fo));
                memset(&fr, 0, sizeof(fr));
                oracle___kfifo_alloc_node(&fo, size / esize, esize, 0, 0);
                __kfifo_alloc_node(&fr, size / esize, esize, 0, 0);
                if (!fo.data || !fr.data)
                    continue;
                // script: fill beyond capacity, drain some, refill, wrap
                static const unsigned int ops[] = { 3, 0, 1, 5, 0, 2, 2, 0, 8, 4, 1, 0, 16, 3, 7 };
                unsigned int sp = 0;
                for (int round = 0; round < 30; round++) {
                    unsigned int amount = ops[sp++ % (sizeof(ops) / sizeof(ops[0]))];
                    unsigned int bytes = amount * (unsigned int)esize;
                    if (bytes > sizeof(srcdata) / 2)
                        bytes = sizeof(srcdata) / 2;
                    if (round % 2 == 0) {
                        unsigned int ro = oracle___kfifo_in(&fo, srcdata, bytes);
                        unsigned int rr = __kfifo_in(&fr, srcdata, bytes);
                        check_int("in ret", ro, rr);
                    } else {
                        uint8_t bo[256], br[256];
                        memset(bo, 0x11, sizeof(bo));
                        memset(br, 0x11, sizeof(br));
                        if (bytes > sizeof(bo))
                            bytes = sizeof(bo);
                        unsigned int ro = oracle___kfifo_out(&fo, bo, bytes);
                        unsigned int rr = __kfifo_out(&fr, br, bytes);
                        check_int("out ret", ro, rr);
                        check_mem("out data", bo, br, sizeof(bo));
                    }
                    check_fifo("op fifo", &fo, &fr, 0);
                    check_mem("fifo memory", fo.data, fr.data, size);
                    // peek and linear probes every step
                    uint8_t bo[256], br[256];
                    memset(bo, 0x22, sizeof(bo));
                    memset(br, 0x22, sizeof(br));
                    unsigned int ro = oracle___kfifo_out_peek(&fo, bo, 13 * esize);
                    unsigned int rr = __kfifo_out_peek(&fr, br, 13 * esize);
                    check_int("peek ret", ro, rr);
                    check_mem("peek data", bo, br, sizeof(bo));
                    unsigned int to = 0xdead, tr = 0xdead;
                    ro = oracle___kfifo_out_linear(&fo, &to, 1000);
                    rr = __kfifo_out_linear(&fr, &tr, 1000);
                    check_int("linear ret", ro, rr);
                    check_int("linear tail", to, tr);
                    ro = oracle___kfifo_out_linear(&fo, (unsigned int *)0, 5);
                    rr = __kfifo_out_linear(&fr, (unsigned int *)0, 5);
                    check_int("linear nulltail ret", ro, rr);
                }
                oracle___kfifo_free(&fo);
                __kfifo_free(&fr);
            }
        }
    }

    // 4. index-wrap boundary: seed in/out near u32 wraparound and operate
    {
        struct __kfifo fo, fr;
        memset(&fo, 0, sizeof(fo));
        memset(&fr, 0, sizeof(fr));
        oracle___kfifo_alloc_node(&fo, 16, 1, 0, 0);
        __kfifo_alloc_node(&fr, 16, 1, 0, 0);
        static const unsigned int seeds[][2] = {
            { 0xfffffff0u, 0xfffffff0u }, { 0xfffffff8u, 0xfffffff0u },
            { 0xffffffffu, 0xfffffff0u }, { 0, 0xfffffff8u },
            { 0x80000000u, 0x7ffffff0u },
        };
        for (size_t s = 0; s < sizeof(seeds) / sizeof(seeds[0]); s++) {
            fo.in = fr.in = seeds[s][0];
            fo.out = fr.out = seeds[s][1];
            // refill identical memory content
            memset(fo.data, 0, 16);
            memset(fr.data, 0, 16);
            unsigned int ro = oracle___kfifo_in(&fo, srcdata, 10);
            unsigned int rr = __kfifo_in(&fr, srcdata, 10);
            check_int("wrap in ret", ro, rr);
            check_fifo("wrap in fifo", &fo, &fr, 0);
            check_mem("wrap in mem", fo.data, fr.data, 16);
            uint8_t bo[32], br[32];
            memset(bo, 0, sizeof(bo));
            memset(br, 0, sizeof(br));
            ro = oracle___kfifo_out(&fo, bo, 12);
            rr = __kfifo_out(&fr, br, 12);
            check_int("wrap out ret", ro, rr);
            check_mem("wrap out data", bo, br, sizeof(bo));
            check_fifo("wrap out fifo", &fo, &fr, 0);
        }
        oracle___kfifo_free(&fo);
        __kfifo_free(&fr);
    }

    // 5. user copies: partial-failure injection matrix at every failure
    //    offset for both segments, element-size scaling, error composition
    {
        for (size_t esize = 1; esize <= 4; esize *= 2) {
            struct __kfifo fo, fr;
            memset(&fo, 0, sizeof(fo));
            memset(&fr, 0, sizeof(fr));
            oracle___kfifo_alloc_node(&fo, 8, esize, 0, 0);
            __kfifo_alloc_node(&fr, 8, esize, 0, 0);
            if (!fo.data || !fr.data)
                continue;
            // fail_after -1 (success), then 0..total bytes
            for (long failat = -1; failat <= 34; failat++) {
                fo.in = fo.out = fr.in = fr.out = 0;
                memset(fo.data, 0, 8 * esize);
                memset(fr.data, 0, 8 * esize);
                copy_in_fail_after = failat;
                unsigned int co = 0xaaaa, cr = 0xaaaa;
                int ro = oracle___kfifo_from_user(&fo, srcdata, 6 * esize, &co);
                int rr = __kfifo_from_user(&fr, srcdata, 6 * esize, &cr);
                check_int("fromuser ret", ro, rr);
                check_int("fromuser copied", co, cr);
                check_fifo("fromuser fifo", &fo, &fr, 0);
                check_mem("fromuser mem", fo.data, fr.data, 8 * esize);
                // now drain through user copies with the same injection
                copy_out_fail_after = failat;
                uint8_t uo[64], ur[64];
                memset(uo, 0x77, sizeof(uo));
                memset(ur, 0x77, sizeof(ur));
                co = cr = 0xbbbb;
                ro = oracle___kfifo_to_user(&fo, uo, 5 * esize, &co);
                rr = __kfifo_to_user(&fr, ur, 5 * esize, &cr);
                check_int("touser ret", ro, rr);
                check_int("touser copied", co, cr);
                check_mem("touser dest", uo, ur, sizeof(uo));
                check_fifo("touser fifo", &fo, &fr, 0);
            }
            copy_in_fail_after = copy_out_fail_after = -1;
            oracle___kfifo_free(&fo);
            __kfifo_free(&fr);
        }
    }

    // 6. record-mode matrix: recsize 1/2, len accounting, max_r machine
    //    semantics including the recsize >= 4 shift-wrap cases
    {
        static const size_t recsizes[] = { 1, 2, 0, 3, 4, 5, 36 };
        static const unsigned int mlens[] = { 0, 1, 2, 254, 255, 256, 300, 65535, 65536, 0xffffffffu };
        for (size_t ri = 0; ri < sizeof(recsizes) / sizeof(recsizes[0]); ri++)
            for (size_t li = 0; li < sizeof(mlens) / sizeof(mlens[0]); li++)
                check_int("max_r", oracle___kfifo_max_r(mlens[li], recsizes[ri]),
                          __kfifo_max_r(mlens[li], recsizes[ri]));

        for (size_t recsize = 1; recsize <= 2; recsize++) {
            struct __kfifo fo, fr;
            memset(&fo, 0, sizeof(fo));
            memset(&fr, 0, sizeof(fr));
            oracle___kfifo_alloc_node(&fo, 64, 1, 0, 0);
            __kfifo_alloc_node(&fr, 64, 1, 0, 0);
            if (!fo.data || !fr.data)
                continue;
            // write a series of records, interrogate, read back, skip
            static const unsigned int reclens[] = { 3, 0, 1, 7, 20, 2, 5 };
            for (unsigned round = 0; round < 21; round++) {
                unsigned int rl = reclens[round % 7];
                unsigned int ro = oracle___kfifo_in_r(&fo, srcdata + round, rl, recsize);
                unsigned int rr = __kfifo_in_r(&fr, srcdata + round, rl, recsize);
                check_int("in_r ret", ro, rr);
                check_fifo("in_r fifo", &fo, &fr, 0);
                check_mem("in_r mem", fo.data, fr.data, 64);
                unsigned int lo = oracle___kfifo_len_r(&fo, recsize);
                unsigned int lr = __kfifo_len_r(&fr, recsize);
                check_int("len_r", lo, lr);
                if ((round % 3) == 2) {
                    uint8_t bo[64], br[64];
                    memset(bo, 0x33, sizeof(bo));
                    memset(br, 0x33, sizeof(br));
                    unsigned int po = oracle___kfifo_out_peek_r(&fo, bo, 200, recsize);
                    unsigned int pr = __kfifo_out_peek_r(&fr, br, 200, recsize);
                    check_int("peek_r ret", po, pr);
                    check_mem("peek_r data", bo, br, sizeof(bo));
                    po = oracle___kfifo_out_r(&fo, bo, 6, recsize);
                    pr = __kfifo_out_r(&fr, br, 6, recsize);
                    check_int("out_r ret", po, pr);
                    check_mem("out_r data", bo, br, sizeof(bo));
                    check_fifo("out_r fifo", &fo, &fr, 0);
                    // linear probe
                    unsigned int to = 77, tr = 77;
                    po = oracle___kfifo_out_linear_r(&fo, &to, 9, recsize);
                    pr = __kfifo_out_linear_r(&fr, &tr, 9, recsize);
                    check_int("linear_r ret", po, pr);
                    check_int("linear_r tail", to, tr);
                    // skip one record when nonempty
                    oracle___kfifo_skip_r(&fo, recsize);
                    __kfifo_skip_r(&fr, recsize);
                    check_fifo("skip_r fifo", &fo, &fr, 0);
                }
            }
            oracle___kfifo_free(&fo);
            __kfifo_free(&fr);
        }
    }

    // 7. record-mode user copies with failure injection
    {
        for (size_t recsize = 1; recsize <= 2; recsize++) {
            for (long failat = -1; failat <= 20; failat += 3) {
                struct __kfifo fo, fr;
                memset(&fo, 0, sizeof(fo));
                memset(&fr, 0, sizeof(fr));
                oracle___kfifo_alloc_node(&fo, 32, 1, 0, 0);
                __kfifo_alloc_node(&fr, 32, 1, 0, 0);
                if (!fo.data || !fr.data)
                    continue;
                copy_in_fail_after = failat;
                unsigned int co = 0xaaaa, cr = 0xaaaa;
                int ro = oracle___kfifo_from_user_r(&fo, srcdata, 10, &co, recsize);
                int rr = __kfifo_from_user_r(&fr, srcdata, 10, &cr, recsize);
                check_int("fromuser_r ret", ro, rr);
                check_int("fromuser_r copied", co, cr);
                check_fifo("fromuser_r fifo", &fo, &fr, 0);
                check_mem("fromuser_r mem", fo.data, fr.data, 32);
                // oversized record (does not fit at all)
                co = cr = 0xaaaa;
                ro = oracle___kfifo_from_user_r(&fo, srcdata, 1000, &co, recsize);
                rr = __kfifo_from_user_r(&fr, srcdata, 1000, &cr, recsize);
                check_int("fromuser_r big ret", ro, rr);
                check_int("fromuser_r big copied", co, cr);
                // drain through user copies with injection
                copy_out_fail_after = failat;
                uint8_t uo[64], ur[64];
                memset(uo, 0x55, sizeof(uo));
                memset(ur, 0x55, sizeof(ur));
                co = cr = 0xbbbb;
                ro = oracle___kfifo_to_user_r(&fo, uo, 8, &co, recsize);
                rr = __kfifo_to_user_r(&fr, ur, 8, &cr, recsize);
                check_int("touser_r ret", ro, rr);
                check_int("touser_r copied", co, cr);
                check_mem("touser_r dest", uo, ur, sizeof(uo));
                check_fifo("touser_r fifo", &fo, &fr, 0);
                copy_in_fail_after = copy_out_fail_after = -1;
                oracle___kfifo_free(&fo);
                __kfifo_free(&fr);
            }
        }
    }

    // 8. dma scatterlist composition: byte-exact sg arrays over wraparound
    //    segments, dma/no-dma variants, and synthetic kernel-space data
    //    addresses exercising both virt_to_phys branches.  The dma path
    //    performs only address arithmetic, never dereferencing fifo->data,
    //    so synthetic addresses are exact test inputs.
    {
        static const uint64_t data_addrs[] = {
            0xffff888000001000ul,       // direct-map branch
            0xffffffff80001000ul,       // kernel-text branch
            0xffff888000000ffful,       // unaligned direct-map
        };
        for (size_t da = 0; da < sizeof(data_addrs) / sizeof(data_addrs[0]); da++) {
            for (int use_dma = 0; use_dma <= 1; use_dma++) {
                uint64_t dma = use_dma ? 0x12345000ul : ~0ull;
                struct __kfifo fo, fr;
                // hand-built fifo over synthetic storage: 32-byte power-of-2
                memset(&fo, 0, sizeof(fo));
                memset(&fr, 0, sizeof(fr));
                fo.mask = fr.mask = 31;
                fo.esize = fr.esize = 1;
                fo.data = fr.data = (void *)(uintptr_t)data_addrs[da];
                // seed a wraparound-friendly occupancy
                fo.in = fr.in = 30;
                fo.out = fr.out = 20;
                for (unsigned int len = 0; len <= 14; len += 3) {
                    for (int nents = 1; nents <= 3; nents++) {
                        struct scatterlist so[4], sr[4];
                        memset(so, 0x66, sizeof(so));
                        memset(sr, 0x66, sizeof(sr));
                        unsigned int ro = oracle___kfifo_dma_out_prepare(&fo, so, nents, len, dma);
                        unsigned int rr = __kfifo_dma_out_prepare(&fr, sr, nents, len, dma);
                        check_int("dma_out ret", ro, rr);
                        check_mem("dma_out sg", so, sr, sizeof(so));
                        memset(so, 0x66, sizeof(so));
                        memset(sr, 0x66, sizeof(sr));
                        ro = oracle___kfifo_dma_in_prepare(&fo, so, nents, len, dma);
                        rr = __kfifo_dma_in_prepare(&fr, sr, nents, len, dma);
                        check_int("dma_in ret", ro, rr);
                        check_mem("dma_in sg", so, sr, sizeof(so));
                    }
                }
                // esize scaling variant
                fo.esize = fr.esize = 4;
                struct scatterlist so[4], sr[4];
                memset(so, 0x66, sizeof(so));
                memset(sr, 0x66, sizeof(sr));
                unsigned int ro = oracle___kfifo_dma_out_prepare(&fo, so, 2, 3, dma);
                unsigned int rr = __kfifo_dma_out_prepare(&fr, sr, 2, 3, dma);
                check_int("dma_out esize ret", ro, rr);
                check_mem("dma_out esize sg", so, sr, sizeof(so));
                memset(so, 0x66, sizeof(so));
                memset(sr, 0x66, sizeof(sr));
                ro = oracle___kfifo_dma_in_prepare(&fo, so, 2, 3, dma);
                rr = __kfifo_dma_in_prepare(&fr, sr, 2, 3, dma);
                check_int("dma_in esize ret", ro, rr);
                check_mem("dma_in esize sg", so, sr, sizeof(so));
            }
        }
    }

    // 9. record-mode dma paths over a real fifo: prepare/finish composition
    {
        struct __kfifo fo, fr;
        memset(&fo, 0, sizeof(fo));
        memset(&fr, 0, sizeof(fr));
        oracle___kfifo_alloc_node(&fo, 32, 1, 0, 0);
        __kfifo_alloc_node(&fr, 32, 1, 0, 0);
        if (fo.data && fr.data) {
            for (size_t recsize = 1; recsize <= 2; recsize++) {
                for (int nents = 1; nents <= 2; nents++) {
                    struct scatterlist so[3], sr[3];
                    memset(so, 0x66, sizeof(so));
                    memset(sr, 0x66, sizeof(sr));
                    unsigned int ro = oracle___kfifo_dma_in_prepare_r(&fo, so, nents, 9, recsize, 0x4000);
                    unsigned int rr = __kfifo_dma_in_prepare_r(&fr, sr, nents, 9, recsize, 0x4000);
                    check_int("dma_in_r ret", ro, rr);
                    check_sg_fields("dma_in_r sg", so, sr, 3);
                    oracle___kfifo_dma_in_finish_r(&fo, 5, recsize);
                    __kfifo_dma_in_finish_r(&fr, 5, recsize);
                    check_fifo("dma_finish_r fifo", &fo, &fr, 0);
                    check_mem("dma_finish_r mem", fo.data, fr.data, 32);
                    memset(so, 0x66, sizeof(so));
                    memset(sr, 0x66, sizeof(sr));
                    ro = oracle___kfifo_dma_out_prepare_r(&fo, so, nents, 4, recsize, ~0ull);
                    rr = __kfifo_dma_out_prepare_r(&fr, sr, nents, 4, recsize, ~0ull);
                    check_int("dma_out_r ret", ro, rr);
                    check_sg_fields("dma_out_r sg", so, sr, 3);
                    // oversized len rejection path
                    memset(so, 0x66, sizeof(so));
                    memset(sr, 0x66, sizeof(sr));
                    ro = oracle___kfifo_dma_out_prepare_r(&fo, so, nents, 600, recsize, 0x4000);
                    rr = __kfifo_dma_out_prepare_r(&fr, sr, nents, 600, recsize, 0x4000);
                    check_int("dma_out_r big ret", ro, rr);
                    check_sg_fields("dma_out_r big sg", so, sr, 3);
                }
            }
            oracle___kfifo_free(&fo);
            __kfifo_free(&fr);
        }
    }

    printf("kfifo differential: %llu checks, %llu failures\n", checks, failures);
    return failures ? 1 : 0;
}
