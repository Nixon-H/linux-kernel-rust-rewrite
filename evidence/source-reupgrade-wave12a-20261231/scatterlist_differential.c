// Differential host harness: pristine Linux 7.3.7 lib/scatterlist.o versus
// the genuine source-level Rust port.  Validation-only tooling; neither the
// harness nor the renamed oracle participates in the kernel build.
//
// Both objects share this file's allocation, memory-model, iterator, xarray,
// printk, unpin, and preempt/current externs.  Allocation is deterministic
// across the two runs: oracle state is snapshotted, the environment is reset,
// and the Rust run must reproduce the same byte state and call metadata.
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>

#define ARRAY_SIZE(x) (sizeof(x) / sizeof((x)[0]))
#define PAGE_SIZE 4096UL
#define SG_CHAIN 1UL
#define SG_END 2UL
#define SG_PAGE_LINK_MASK 3UL
#define SG_MAX_SINGLE_ALLOC 128U
#define ITER_UBUF 0U
#define ITER_IOVEC 1U
#define ITER_BVEC 2U
#define ITER_KVEC 3U
#define ITER_FOLIOQ 4U
#define ITER_XARRAY 5U
#define SG_MITER_ATOMIC 1U
#define SG_MITER_TO_SG 2U
#define SG_MITER_FROM_SG 4U
#define SG_MITER_LOCAL 8U

struct scatterlist {
    unsigned long page_link;
    unsigned int offset;
    unsigned int length;
    uint64_t dma_address;
    unsigned int dma_length;
    unsigned int harness_pad;
};
struct sg_table {
    struct scatterlist *sgl;
    unsigned int nents;
    unsigned int orig_nents;
};
struct sg_append_table {
    struct sg_table sgt;
    struct scatterlist *prv;
    unsigned int total_nents;
};
struct sg_page_iter {
    struct scatterlist *sg;
    unsigned int sg_pgoffset;
    unsigned int __nents;
    unsigned long __pg_advance;
};
struct sg_dma_page_iter {
    struct sg_page_iter base;
};
struct sg_mapping_iter {
    struct page *page;
    void *addr;
    size_t length;
    size_t consumed;
    struct sg_page_iter piter;
    unsigned int __offset;
    unsigned int __remaining;
    unsigned int __flags;
};
struct bio_vec_exact {
    void *bv_page;
    unsigned int bv_len;
    unsigned int bv_offset;
};
struct kvec_exact {
    void *iov_base;
    size_t iov_len;
};
struct iov_iter_exact {
    uint8_t iter_type;
    uint8_t nofault;
    uint8_t data_source;
    uint8_t pad0[5];
    size_t iov_offset;
    void *union_ptr;
    size_t count;
    unsigned long final_word;
};
struct xa_state_exact {
    void *xa;
    unsigned long xa_index;
    uint8_t xa_shift;
    uint8_t xa_sibs;
    uint8_t xa_offset;
    uint8_t xa_pad;
    unsigned int pad32;
    void *xa_node;
    void *xa_alloc;
    void *xa_update;
    void *xa_lru;
};
struct xa_node_exact {
    uint8_t shift;
    uint8_t offset;
    uint8_t count;
    uint8_t nr_values;
    uint32_t pad0;
    void *parent;
    void *array;
    uint64_t union_words[2];
    void *slots[64];
    uint64_t rest[24];
};
struct folio_queue_exact {
    uint64_t batch_header;
    void *folios[31];
    uint8_t orders[31];
    uint8_t pad_after_orders;
    void *next;
    void *prev;
    unsigned long marks;
    unsigned long marks2;
    unsigned int rreq_id;
    unsigned int debug_id;
};

#define CHECK_OFFSET(ty, field, off) \
    _Static_assert(__builtin_offsetof(ty, field) == (off), #ty "." #field)
CHECK_OFFSET(struct scatterlist, page_link, 0);
CHECK_OFFSET(struct scatterlist, offset, 8);
CHECK_OFFSET(struct scatterlist, length, 12);
CHECK_OFFSET(struct scatterlist, dma_address, 16);
CHECK_OFFSET(struct scatterlist, dma_length, 24);
_Static_assert(sizeof(struct scatterlist) == 32, "scatterlist size");
CHECK_OFFSET(struct sg_table, sgl, 0);
CHECK_OFFSET(struct sg_table, nents, 8);
CHECK_OFFSET(struct sg_table, orig_nents, 12);
CHECK_OFFSET(struct sg_append_table, prv, 16);
CHECK_OFFSET(struct sg_append_table, total_nents, 24);
CHECK_OFFSET(struct sg_mapping_iter, page, 0);
CHECK_OFFSET(struct sg_mapping_iter, addr, 8);
CHECK_OFFSET(struct sg_mapping_iter, length, 16);
CHECK_OFFSET(struct sg_mapping_iter, consumed, 24);
CHECK_OFFSET(struct sg_mapping_iter, piter, 32);
CHECK_OFFSET(struct sg_mapping_iter, __offset, 56);
CHECK_OFFSET(struct sg_mapping_iter, __remaining, 60);
CHECK_OFFSET(struct sg_mapping_iter, __flags, 64);
_Static_assert(sizeof(struct sg_mapping_iter) == 72, "sg_mapping_iter size");
CHECK_OFFSET(struct iov_iter_exact, iov_offset, 8);
CHECK_OFFSET(struct iov_iter_exact, union_ptr, 16);
CHECK_OFFSET(struct iov_iter_exact, count, 24);
CHECK_OFFSET(struct iov_iter_exact, final_word, 32);
_Static_assert(sizeof(struct iov_iter_exact) == 40, "iov_iter size");
CHECK_OFFSET(struct xa_state_exact, xa_node, 24);
CHECK_OFFSET(struct xa_node_exact, slots, 40);
CHECK_OFFSET(struct folio_queue_exact, folios, 8);
CHECK_OFFSET(struct folio_queue_exact, orders, 256);
CHECK_OFFSET(struct folio_queue_exact, next, 288);
_Static_assert(sizeof(struct folio_queue_exact) == 328, "folio_queue size");

// ---------------------------------------------------------------------------
// Harness kernel externs and deterministic memory model.
// ---------------------------------------------------------------------------

#define POOL_SIZE (1024U * 1024U)
#define ARENA_PAGES 512U
#define PAGE_ARRAY_BYTES (ARENA_PAGES * 64U)
static unsigned char kmalloc_pool[POOL_SIZE] __attribute__((aligned(64)));
static unsigned char arena[ARENA_PAGES * PAGE_SIZE] __attribute__((aligned(4096)));
static unsigned char synthetic_pages[PAGE_ARRAY_BYTES] __attribute__((aligned(64)));
static unsigned char snap_pool[POOL_SIZE];
static unsigned char snap_arena[ARENA_PAGES * PAGE_SIZE];
static unsigned char snap_pages[PAGE_ARRAY_BYTES];

// These are the memory-model objects read by both implementations.  With
// no-pie harness storage at low user addresses and page_offset_base == 0,
// the x86 carry-trick composition is the identity direct map for arena memory.
unsigned long phys_base = 0x100000000UL;
unsigned long page_offset_base = 0;
unsigned long vmemmap_base;

static size_t pool_pos;
static uint64_t frame_bits[ARENA_PAGES / 64];
static unsigned long kmalloc_calls;
static unsigned long alloc_page_calls;
static unsigned long free_page_calls;
static unsigned long get_free_pages_calls;
static int kmalloc_fail_after = -1;
static int alloc_pages_fail_after = -1;

#define MAX_LOG 128
static void *unpin_log[MAX_LOG];
static unsigned int unpin_count;
static unsigned long preempt_thunk_calls;
static int printk_calls;
static char printk_last_fmt[128];
static unsigned long printk_last_arg0;
static unsigned long printk_last_arg1;

// The x86 objects use %gs forms.  Userspace %gs base is zero on this host,
// making those instructions address these ordinary harness symbols.  This is
// intentionally tested by the atomic/xarray differential sections.
unsigned long __preempt_count;
static unsigned char fake_task[4096] __attribute__((aligned(64)));
void *const_current_task = fake_task;

void preempt_schedule_thunk(void)
{
    preempt_thunk_calls++;
}

static unsigned int *pagefault_disabled_word(void)
{
    return (unsigned int *)(fake_task + 0x79c);
}

static int frame_is_free(unsigned int n)
{
    return (frame_bits[n / 64] & (1ULL << (n % 64))) == 0;
}

static void frame_mark(unsigned int n, int used)
{
    if (used)
        frame_bits[n / 64] |= 1ULL << (n % 64);
    else
        frame_bits[n / 64] &= ~(1ULL << (n % 64));
}

static void *frame_addr(unsigned int n)
{
    return arena + (size_t)n * PAGE_SIZE;
}

static void *page_from_frame(unsigned int n)
{
    return (void *)(vmemmap_base + ((unsigned long)(uintptr_t)frame_addr(n) >> 12) * 64U);
}

static int alloc_frames(unsigned int order)
{
    unsigned int need = 1U << order;
    for (unsigned int start = 0; start + need <= ARENA_PAGES; start += need) {
        unsigned int j;
        for (j = 0; j < need; j++)
            if (!frame_is_free(start + j))
                break;
        if (j == need) {
            for (j = 0; j < need; j++)
                frame_mark(start + j, 1);
            memset(frame_addr(start), 0, (size_t)need * PAGE_SIZE);
            return (int)start;
        }
    }
    return -1;
}

static void free_frames_at(unsigned int start, unsigned int order)
{
    unsigned int need = 1U << order;
    for (unsigned int j = 0; j < need; j++)
        frame_mark(start + j, 0);
}

void *__kmalloc_noprof(size_t size, unsigned int flags)
{
    (void)flags;
    unsigned long call = ++kmalloc_calls;
    if (kmalloc_fail_after >= 0 && (long)call > kmalloc_fail_after)
        return (void *)0;
    pool_pos = (pool_pos + 63U) & ~63UL;
    if (pool_pos + size + 64U > POOL_SIZE)
        return (void *)0;
    void *p = kmalloc_pool + pool_pos;
    pool_pos += (size + 63U) & ~63UL;
    memset(p, 0, size ? size : 1);
    return p;
}

void kfree(const void *p)
{
    (void)p;
}

void *alloc_pages_node_noprof(int node, unsigned int gfp, unsigned int order)
{
    (void)node;
    (void)gfp;
    unsigned long call = ++alloc_page_calls;
    if (alloc_pages_fail_after >= 0 && (long)call > alloc_pages_fail_after)
        return (void *)0;
    int frame = alloc_frames(order);
    if (frame < 0)
        return (void *)0;
    return page_from_frame((unsigned int)frame);
}

void __free_pages(void *page, unsigned int order)
{
    free_page_calls++;
    if (!page)
        return;
    uintptr_t idx64 = ((uintptr_t)page - (uintptr_t)vmemmap_base) / 64U;
    uintptr_t phys = idx64 * PAGE_SIZE;
    unsigned int frame = (unsigned int)(phys >> 12);
    if (frame < ARENA_PAGES)
        free_frames_at(frame, order);
}

unsigned long get_free_pages_noprof(unsigned int gfp, unsigned int order)
{
    (void)gfp;
    get_free_pages_calls++;
    int frame = alloc_frames(order);
    if (frame < 0)
        return 0;
    return (unsigned long)(uintptr_t)frame_addr((unsigned int)frame);
}

void free_pages(unsigned long addr, unsigned int order)
{
    if (!addr)
        return;
    uintptr_t off = (uintptr_t)addr - (uintptr_t)arena;
    unsigned int frame = (unsigned int)(off >> 12);
    if (frame < ARENA_PAGES)
        free_frames_at(frame, order);
}

void unpin_user_page(void *page)
{
    if (unpin_count < MAX_LOG)
        unpin_log[unpin_count] = page;
    unpin_count++;
}

int _printk(const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    strncpy(printk_last_fmt, fmt ? fmt : "(null)", sizeof(printk_last_fmt) - 1);
    printk_last_arg0 = (unsigned long)va_arg(ap, unsigned long);
    printk_last_arg1 = (unsigned long)va_arg(ap, unsigned long);
    va_end(ap);
    printk_calls++;
    return 0;
}

// vmalloc/module composition controls.  A small aligned host range is treated
// as vmalloc space and each page is explicitly mapped to a synthetic page.
#define VMALLOC_PAGES 16U
static unsigned char vmalloc_area[VMALLOC_PAGES * PAGE_SIZE] __attribute__((aligned(4096)));
static void *vmalloc_page_map[VMALLOC_PAGES];

int is_vmalloc_or_module_addr(const void *addr)
{
    uintptr_t x = (uintptr_t)addr;
    return x >= (uintptr_t)vmalloc_area &&
           x < (uintptr_t)vmalloc_area + sizeof(vmalloc_area);
}

void *vmalloc_to_page(const void *addr)
{
    uintptr_t off = (uintptr_t)addr - (uintptr_t)vmalloc_area;
    unsigned int idx = (unsigned int)(off >> 12);
    if (idx >= VMALLOC_PAGES)
        return (void *)0;
    return vmalloc_page_map[idx];
}

void iov_iter_advance(void *iter_vp, size_t n)
{
    struct iov_iter_exact *iter = iter_vp;
    iter->count -= n;
    iter->iov_offset += n;
}

struct extract_step {
    long result;
    unsigned int offset;
    int start_frame;
};
static struct extract_step extract_steps[8];
static unsigned int extract_nsteps;
static unsigned int extract_step_idx;
static size_t extract_call_maxsize[16];
static unsigned int extract_call_maxpages[16];
static unsigned int extract_call_flags[16];
static unsigned int extract_calls;

long iov_iter_extract_pages(void *iter_vp, void ***pages, size_t maxsize,
                            unsigned int maxpages, unsigned int flags,
                            size_t *offset0)
{
    struct iov_iter_exact *iter = iter_vp;
    if (extract_calls < ARRAY_SIZE(extract_call_maxsize)) {
        extract_call_maxsize[extract_calls] = maxsize;
        extract_call_maxpages[extract_calls] = maxpages;
        extract_call_flags[extract_calls] = flags;
    }
    extract_calls++;
    if (extract_step_idx >= extract_nsteps)
        return -14;
    struct extract_step step = extract_steps[extract_step_idx++];
    if (step.result <= 0)
        return step.result;
    size_t bytes = (size_t)step.result;
    if (bytes > maxsize)
        bytes = maxsize;
    if (bytes > (size_t)maxpages * PAGE_SIZE - step.offset)
        bytes = (size_t)maxpages * PAGE_SIZE - step.offset;
    unsigned int npages = (unsigned int)(((size_t)step.offset + bytes + PAGE_SIZE - 1) / PAGE_SIZE);
    for (unsigned int i = 0; i < npages; i++)
        pages[0][i] = page_from_frame((unsigned int)(step.start_frame + (int)i));
    *offset0 = step.offset;
    // The real extraction helper advances user-backed iterators.  This simple
    // deterministic advance is shared by both implementations and deliberately
    // exposes whether scatterlist adds a second advance.
    iter->count -= bytes;
    iter->iov_offset += bytes;
    return (long)bytes;
}

// Shared xarray model.  Tests fill node slots directly.  xas_find resolves the
// state's current index in the first 64-entry chunk and establishes a valid
// leaf-node fast path, thereby exercising the inline continuation code in the
// objects under test rather than hiding the whole walk behind the extern.
static struct xa_node_exact shared_xa_node __attribute__((aligned(64)));
static void *shared_xarray_storage[2];

void *xas_find(void *xas_vp, unsigned long max)
{
    struct xa_state_exact *xas = xas_vp;
    unsigned long idx = xas->xa_index;
    if (idx >= max || idx >= 64)
        return (void *)0;
    unsigned int off = idx & 63U;
    void *entry = shared_xa_node.slots[off];
    xas->xa_node = &shared_xa_node;
    xas->xa_offset = (uint8_t)off;
    return entry;
}

static void memory_model_init(void)
{
    vmemmap_base = (unsigned long)(uintptr_t)synthetic_pages -
                   ((unsigned long)(uintptr_t)arena >> 12) * 64U;
}

static void env_reset(void)
{
    memset(kmalloc_pool, 0, sizeof(kmalloc_pool));
    memset(arena, 0, sizeof(arena));
    memset(synthetic_pages, 0, sizeof(synthetic_pages));
    memset(vmalloc_area, 0, sizeof(vmalloc_area));
    memset(vmalloc_page_map, 0, sizeof(vmalloc_page_map));
    memset(&shared_xa_node, 0, sizeof(shared_xa_node));
    memset(shared_xarray_storage, 0, sizeof(shared_xarray_storage));
    pool_pos = 0;
    memset(frame_bits, 0, sizeof(frame_bits));
    kmalloc_calls = 0;
    alloc_page_calls = 0;
    free_page_calls = 0;
    get_free_pages_calls = 0;
    kmalloc_fail_after = -1;
    alloc_pages_fail_after = -1;
    memset(unpin_log, 0, sizeof(unpin_log));
    unpin_count = 0;
    preempt_thunk_calls = 0;
    printk_calls = 0;
    memset(printk_last_fmt, 0, sizeof(printk_last_fmt));
    printk_last_arg0 = 0;
    printk_last_arg1 = 0;
    __preempt_count = 0;
    memset(fake_task, 0, sizeof(fake_task));
    const_current_task = fake_task;
    memset(extract_steps, 0, sizeof(extract_steps));
    extract_nsteps = 0;
    extract_step_idx = 0;
    memset(extract_call_maxsize, 0, sizeof(extract_call_maxsize));
    memset(extract_call_maxpages, 0, sizeof(extract_call_maxpages));
    memset(extract_call_flags, 0, sizeof(extract_call_flags));
    extract_calls = 0;
}

struct env_snapshot {
    size_t pool_pos;
    uint64_t frame_bits[ARENA_PAGES / 64];
    unsigned long kmalloc_calls;
    unsigned long alloc_page_calls;
    unsigned long free_page_calls;
    unsigned long get_free_pages_calls;
    int kmalloc_fail_after;
    int alloc_pages_fail_after;
    void *unpin_log[MAX_LOG];
    unsigned int unpin_count;
    unsigned long preempt_thunk_calls;
    int printk_calls;
    char printk_last_fmt[128];
    unsigned long printk_last_arg0;
    unsigned long printk_last_arg1;
    unsigned long preempt_count;
    unsigned int pagefault_disabled;
    unsigned int extract_nsteps;
    unsigned int extract_step_idx;
    size_t extract_call_maxsize[16];
    unsigned int extract_call_maxpages[16];
    unsigned int extract_call_flags[16];
    unsigned int extract_calls;
};
static struct env_snapshot env_snap;

static void save_env(void)
{
    memcpy(snap_pool, kmalloc_pool, sizeof(kmalloc_pool));
    memcpy(snap_arena, arena, sizeof(arena));
    memcpy(snap_pages, synthetic_pages, sizeof(synthetic_pages));
    memset(&env_snap, 0, sizeof(env_snap));
    env_snap.pool_pos = pool_pos;
    memcpy(env_snap.frame_bits, frame_bits, sizeof(frame_bits));
    env_snap.kmalloc_calls = kmalloc_calls;
    env_snap.alloc_page_calls = alloc_page_calls;
    env_snap.free_page_calls = free_page_calls;
    env_snap.get_free_pages_calls = get_free_pages_calls;
    env_snap.kmalloc_fail_after = kmalloc_fail_after;
    env_snap.alloc_pages_fail_after = alloc_pages_fail_after;
    memcpy(env_snap.unpin_log, unpin_log, sizeof(unpin_log));
    env_snap.unpin_count = unpin_count;
    env_snap.preempt_thunk_calls = preempt_thunk_calls;
    env_snap.printk_calls = printk_calls;
    memcpy(env_snap.printk_last_fmt, printk_last_fmt, sizeof(printk_last_fmt));
    env_snap.printk_last_arg0 = printk_last_arg0;
    env_snap.printk_last_arg1 = printk_last_arg1;
    env_snap.preempt_count = __preempt_count;
    env_snap.pagefault_disabled = *pagefault_disabled_word();
    env_snap.extract_nsteps = extract_nsteps;
    env_snap.extract_step_idx = extract_step_idx;
    memcpy(env_snap.extract_call_maxsize, extract_call_maxsize, sizeof(extract_call_maxsize));
    memcpy(env_snap.extract_call_maxpages, extract_call_maxpages, sizeof(extract_call_maxpages));
    memcpy(env_snap.extract_call_flags, extract_call_flags, sizeof(extract_call_flags));
    env_snap.extract_calls = extract_calls;
}

// ---------------------------------------------------------------------------
// Objects under test.
// ---------------------------------------------------------------------------

#define SG_API(prefix) \
    extern int prefix##sg_nents(struct scatterlist *sg); \
    extern int prefix##sg_nents_for_len(struct scatterlist *sg, uint64_t len); \
    extern int prefix##sg_nents_for_dma(struct scatterlist *sgl, unsigned int sglen, size_t len); \
    extern struct scatterlist *prefix##sg_last(struct scatterlist *sgl, unsigned int nents); \
    extern void prefix##sg_init_table(struct scatterlist *sgl, unsigned int nents); \
    extern void prefix##sg_init_one(struct scatterlist *sg, const void *buf, unsigned int buflen); \
    extern void prefix##__sg_free_table(struct sg_table *table, unsigned int max_ents, unsigned int nents_first_chunk, void (*free_fn)(struct scatterlist *, unsigned int), unsigned int num_ents); \
    extern void prefix##sg_free_append_table(struct sg_append_table *table); \
    extern void prefix##sg_free_table(struct sg_table *table); \
    extern int prefix##__sg_alloc_table(struct sg_table *table, unsigned int nents, unsigned int max_ents, struct scatterlist *first_chunk, unsigned int nents_first_chunk, unsigned int gfp_mask, void *(*alloc_fn)(unsigned int, unsigned int)); \
    extern int prefix##sg_alloc_table(struct sg_table *table, unsigned int nents, unsigned int gfp_mask); \
    extern int prefix##sg_alloc_append_table_from_pages(struct sg_append_table *append, void **pages, unsigned int n_pages, unsigned int offset, unsigned long size, unsigned int max_segment, unsigned int left_pages, unsigned int gfp_mask); \
    extern int prefix##sg_alloc_table_from_pages_segment(struct sg_table *table, void **pages, unsigned int n_pages, unsigned int offset, unsigned long size, unsigned int max_segment, unsigned int gfp_mask); \
    extern struct scatterlist *prefix##sgl_alloc_order(unsigned long long length, unsigned int order, bool chainable, unsigned int gfp, unsigned int *nent_p); \
    extern struct scatterlist *prefix##sgl_alloc(unsigned long long length, unsigned int gfp, unsigned int *nent_p); \
    extern void prefix##sgl_free_n_order(struct scatterlist *sgl, int nents, int order); \
    extern void prefix##sgl_free_order(struct scatterlist *sgl, int order); \
    extern void prefix##sgl_free(struct scatterlist *sgl); \
    extern void prefix##__sg_page_iter_start(struct sg_page_iter *piter, struct scatterlist *sglist, unsigned int nents, unsigned long pgoffset); \
    extern bool prefix##__sg_page_iter_next(struct sg_page_iter *piter); \
    extern bool prefix##__sg_page_iter_dma_next(struct sg_dma_page_iter *iter); \
    extern void prefix##sg_miter_start(struct sg_mapping_iter *miter, struct scatterlist *sgl, unsigned int nents, unsigned int flags); \
    extern bool prefix##sg_miter_skip(struct sg_mapping_iter *miter, long offset); \
    extern bool prefix##sg_miter_next(struct sg_mapping_iter *miter); \
    extern void prefix##sg_miter_stop(struct sg_mapping_iter *miter); \
    extern size_t prefix##sg_copy_buffer(struct scatterlist *sgl, unsigned int nents, void *buf, size_t buflen, long skip, bool to_buffer); \
    extern size_t prefix##sg_copy_from_buffer(struct scatterlist *sgl, unsigned int nents, const void *buf, size_t buflen); \
    extern size_t prefix##sg_copy_to_buffer(struct scatterlist *sgl, unsigned int nents, void *buf, size_t buflen); \
    extern size_t prefix##sg_pcopy_from_buffer(struct scatterlist *sgl, unsigned int nents, const void *buf, size_t buflen, long skip); \
    extern size_t prefix##sg_pcopy_to_buffer(struct scatterlist *sgl, unsigned int nents, void *buf, size_t buflen, long skip); \
    extern size_t prefix##sg_zero_buffer(struct scatterlist *sgl, unsigned int nents, size_t buflen, long skip); \
    extern long prefix##extract_iter_to_sg(void *iter, size_t maxsize, struct sg_table *table, unsigned int sg_max, unsigned int flags)

SG_API();
SG_API(oracle_);

// ---------------------------------------------------------------------------
// Comparison and test utilities.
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

static void check_env(const char *what)
{
    check_mem("pool state", snap_pool, kmalloc_pool, sizeof(kmalloc_pool));
    check_mem("arena state", snap_arena, arena, sizeof(arena));
    check_mem("synthetic page state", snap_pages, synthetic_pages, sizeof(synthetic_pages));
    check_int("pool position", (long long)env_snap.pool_pos, (long long)pool_pos);
    check_mem("frame bitmap", env_snap.frame_bits, frame_bits, sizeof(frame_bits));
    check_int("kmalloc calls", (long long)env_snap.kmalloc_calls, (long long)kmalloc_calls);
    check_int("alloc pages calls", (long long)env_snap.alloc_page_calls, (long long)alloc_page_calls);
    check_int("free pages calls", (long long)env_snap.free_page_calls, (long long)free_page_calls);
    check_int("get free pages calls", (long long)env_snap.get_free_pages_calls, (long long)get_free_pages_calls);
    check_mem("unpin log", env_snap.unpin_log, unpin_log, sizeof(unpin_log));
    check_int("unpin count", env_snap.unpin_count, unpin_count);
    check_int("preempt thunk calls", (long long)env_snap.preempt_thunk_calls, (long long)preempt_thunk_calls);
    check_int("printk calls", env_snap.printk_calls, printk_calls);
    check_mem("printk format", env_snap.printk_last_fmt, printk_last_fmt, sizeof(printk_last_fmt));
    checks++;
    if ((env_snap.printk_last_arg0 == 0) != (printk_last_arg0 == 0) ||
        (env_snap.printk_last_arg0 && printk_last_arg0 &&
         strcmp((const char *)(uintptr_t)env_snap.printk_last_arg0,
                (const char *)(uintptr_t)printk_last_arg0) != 0)) {
        failures++;
        if (failures < 80)
            printf("FAIL printk arg0 string\n");
    }
    check_int("printk arg1", (long long)env_snap.printk_last_arg1, (long long)printk_last_arg1);
    check_int("preempt count", (long long)env_snap.preempt_count, (long long)__preempt_count);
    check_int("pagefault disabled", env_snap.pagefault_disabled, *pagefault_disabled_word());
    check_int("extract step index", env_snap.extract_step_idx, extract_step_idx);
    check_mem("extract maxsize log", env_snap.extract_call_maxsize, extract_call_maxsize, sizeof(extract_call_maxsize));
    check_mem("extract maxpages log", env_snap.extract_call_maxpages, extract_call_maxpages, sizeof(extract_call_maxpages));
    check_mem("extract flags log", env_snap.extract_call_flags, extract_call_flags, sizeof(extract_call_flags));
    check_int("extract calls", env_snap.extract_calls, extract_calls);
    checks++;
    if (failures == 0 || failures < 80)
        (void)what;
}

static void sg_fill_entry(struct scatterlist *sg, void *page, unsigned int off,
                          unsigned int len, unsigned int dma_len)
{
    memset(sg, 0, sizeof(*sg));
    sg->page_link = (unsigned long)(uintptr_t)page;
    sg->offset = off;
    sg->length = len;
    sg->dma_length = dma_len;
}

static void fill_pattern(unsigned char *dst, size_t len, uint32_t seed)
{
    for (size_t i = 0; i < len; i++) {
        seed = seed * 1664525U + 1013904223U;
        dst[i] = (unsigned char)(seed >> 24);
    }
}

// Shared scratch objects.  Reusing the same storage in both runs makes even
// self-referential chain pointers bit-identical; oracle results are copied
// before the environment is reset.
static struct scatterlist scratch_sg[512] __attribute__((aligned(64)));
static struct scatterlist scratch_sg_copy[512] __attribute__((aligned(64)));
static struct sg_table scratch_table, scratch_table_copy;
static struct sg_append_table scratch_append, scratch_append_copy;
static struct iov_iter_exact scratch_iter, scratch_iter_copy;
static struct bio_vec_exact scratch_bvec[32];
static struct kvec_exact scratch_kvec[32];
static struct folio_queue_exact scratch_fq[3];
static void *scratch_page_array[128];
static unsigned char linear_a[32768], linear_b[32768], linear_copy[32768];

static void *test_alloc_fn(unsigned int nents, unsigned int gfp)
{
    return __kmalloc_noprof((size_t)nents * sizeof(struct scatterlist), gfp);
}

static void test_free_fn(struct scatterlist *sg, unsigned int nents)
{
    (void)nents;
    kfree(sg);
}

// Basic non-chain and chain traversal, nents, length, DMA count, and last.
static void test_basic_queries(void)
{
    static const unsigned int lens[] = {0, 1, 17, 4095, 4096, 4097, 65536};
    static const unsigned int dma_lens[] = {1, 4096, 8191};
    static const size_t dma_blocks[] = {1, 4096, 8192, 65536};

    for (size_t li = 0; li < ARRAY_SIZE(lens); li++) {
        int fo = 0, fr = 0;
        env_reset();
        memset(scratch_sg, 0, sizeof(scratch_sg));
        int f0 = alloc_frames(0);
        int f1 = alloc_frames(0);
        sg_fill_entry(&scratch_sg[0], page_from_frame((unsigned)f0), 3, lens[li], dma_lens[li % 3]);
        sg_fill_entry(&scratch_sg[1], page_from_frame((unsigned)f1), 0, 8192, 9000);
        scratch_sg[1].page_link |= SG_END;
        fo = oracle_sg_nents(scratch_sg);
        int lo = oracle_sg_nents_for_len(scratch_sg, lens[li] + 4096);
        struct scatterlist *lasto = oracle_sg_last(scratch_sg, 2);
        memcpy(scratch_sg_copy, scratch_sg, sizeof(scratch_sg));
        save_env();

        env_reset();
        memset(scratch_sg, 0, sizeof(scratch_sg));
        f0 = alloc_frames(0);
        f1 = alloc_frames(0);
        sg_fill_entry(&scratch_sg[0], page_from_frame((unsigned)f0), 3, lens[li], dma_lens[li % 3]);
        sg_fill_entry(&scratch_sg[1], page_from_frame((unsigned)f1), 0, 8192, 9000);
        scratch_sg[1].page_link |= SG_END;
        fr = sg_nents(scratch_sg);
        int lr = sg_nents_for_len(scratch_sg, lens[li] + 4096);
        struct scatterlist *lastr = sg_last(scratch_sg, 2);
        check_int("basic sg_nents", fo, fr);
        check_int("basic sg_nents_for_len", lo, lr);
        check_ptr("basic sg_last", lasto, lastr);
        check_mem("basic sg memory", scratch_sg_copy, scratch_sg, 2 * sizeof(struct scatterlist));
        check_env("basic");
    }

    for (size_t bi = 0; bi < ARRAY_SIZE(dma_blocks); bi++) {
        env_reset();
        memset(scratch_sg, 0, sizeof(scratch_sg));
        int f0 = alloc_frames(0);
        sg_fill_entry(&scratch_sg[0], page_from_frame((unsigned)f0), 13, 5000, dma_lens[bi % ARRAY_SIZE(dma_lens)]);
        scratch_sg[0].page_link |= SG_END;
        int fo = oracle_sg_nents_for_dma(scratch_sg, 1, dma_blocks[bi]);
        save_env();
        env_reset();
        memset(scratch_sg, 0, sizeof(scratch_sg));
        f0 = alloc_frames(0);
        sg_fill_entry(&scratch_sg[0], page_from_frame((unsigned)f0), 13, 5000, dma_lens[bi % ARRAY_SIZE(dma_lens)]);
        scratch_sg[0].page_link |= SG_END;
        int fr = sg_nents_for_dma(scratch_sg, 1, dma_blocks[bi]);
        check_int("sg_nents_for_dma", fo, fr);
        check_env("dma nents");
    }
}

// Chain traversal uses the same scratch storage in both runs, so chain pointer
// bits are byte-identical as well as semantically identical.
static void test_chain_queries(void)
{
    env_reset();
    memset(scratch_sg, 0, sizeof(scratch_sg));
    int f0 = alloc_frames(0);
    int f1 = alloc_frames(0);
    int f2 = alloc_frames(0);
    sg_fill_entry(&scratch_sg[0], page_from_frame((unsigned)f0), 0, 100, 100);
    sg_fill_entry(&scratch_sg[1], page_from_frame((unsigned)f1), 0, 200, 200);
    scratch_sg[2].page_link = ((unsigned long)(uintptr_t)&scratch_sg[3] | SG_CHAIN) & ~SG_END;
    sg_fill_entry(&scratch_sg[3], page_from_frame((unsigned)f2), 0, 300, 300);
    sg_fill_entry(&scratch_sg[4], page_from_frame((unsigned)f0), 0, 400, 400);
    scratch_sg[4].page_link |= SG_END;
    int no = oracle_sg_nents(scratch_sg);
    int lo = oracle_sg_nents_for_len(scratch_sg, 701);
    struct scatterlist *lasto = oracle_sg_last(scratch_sg, 4);
    memcpy(scratch_sg_copy, scratch_sg, sizeof(scratch_sg));
    save_env();

    env_reset();
    memset(scratch_sg, 0, sizeof(scratch_sg));
    f0 = alloc_frames(0);
    f1 = alloc_frames(0);
    f2 = alloc_frames(0);
    sg_fill_entry(&scratch_sg[0], page_from_frame((unsigned)f0), 0, 100, 100);
    sg_fill_entry(&scratch_sg[1], page_from_frame((unsigned)f1), 0, 200, 200);
    scratch_sg[2].page_link = ((unsigned long)(uintptr_t)&scratch_sg[3] | SG_CHAIN) & ~SG_END;
    sg_fill_entry(&scratch_sg[3], page_from_frame((unsigned)f2), 0, 300, 300);
    sg_fill_entry(&scratch_sg[4], page_from_frame((unsigned)f0), 0, 400, 400);
    scratch_sg[4].page_link |= SG_END;
    int nr = sg_nents(scratch_sg);
    int lr = sg_nents_for_len(scratch_sg, 701);
    struct scatterlist *lastr = sg_last(scratch_sg, 4);
    check_int("chain sg_nents", no, nr);
    check_int("chain sg_nents_for_len", lo, lr);
    check_ptr("chain sg_last", lasto, lastr);
    check_mem("chain sg memory", scratch_sg_copy, scratch_sg, 6 * sizeof(struct scatterlist));
    check_env("chain");
}

// sg_init_table/init_one byte composition, including the virt_to_page memory
// model and exact end-bit handling.
static void test_init_functions(void)
{
    static const unsigned int counts[] = {1, 2, 7, 31};
    for (size_t ci = 0; ci < ARRAY_SIZE(counts); ci++) {
        env_reset();
        memset(scratch_sg, 0xaa, sizeof(scratch_sg));
        int frame = alloc_frames(0);
        unsigned char *buf = frame_addr((unsigned int)frame);
        oracle_sg_init_table(scratch_sg, counts[ci]);
        oracle_sg_init_one(&scratch_sg[counts[ci]], buf + 123, 777);
        memcpy(scratch_sg_copy, scratch_sg, sizeof(scratch_sg));
        save_env();

        env_reset();
        memset(scratch_sg, 0xaa, sizeof(scratch_sg));
        frame = alloc_frames(0);
        buf = frame_addr((unsigned int)frame);
        sg_init_table(scratch_sg, counts[ci]);
        sg_init_one(&scratch_sg[counts[ci]], buf + 123, 777);
        check_mem("init sg entries", scratch_sg_copy, scratch_sg, (counts[ci] + 1) * sizeof(struct scatterlist));
        check_env("init");
    }
}


// Allocation and free behavior for the default table allocator.  The entire
// deterministic pool/arena state is compared, including chunk linkage bytes.
static void test_sg_alloc_table_matrix(void)
{
    static const unsigned int cases[] = {1, 2, 127, 128, 129, 255, 256, 260};
    for (size_t ci = 0; ci < ARRAY_SIZE(cases); ci++) {
        env_reset();
        memset(&scratch_table, 0xaa, sizeof(scratch_table));
        int ro = oracle_sg_alloc_table(&scratch_table, cases[ci], 0x1234);
        if (!ro)
            oracle_sg_free_table(&scratch_table);
        scratch_table_copy = scratch_table;
        save_env();

        env_reset();
        memset(&scratch_table, 0xaa, sizeof(scratch_table));
        int rr = sg_alloc_table(&scratch_table, cases[ci], 0x1234);
        if (!rr)
            sg_free_table(&scratch_table);
        check_int("sg_alloc_table return", ro, rr);
        check_mem("sg_alloc_table header", &scratch_table_copy, &scratch_table, sizeof(scratch_table));
        check_env("sg_alloc_table");
    }

    // Injection after zero and after one successful kmalloc allocation.  The
    // second case forces partial-chain cleanup for nents > 128.
    for (int fail = 0; fail <= 1; fail++) {
        env_reset();
        kmalloc_fail_after = fail;
        memset(&scratch_table, 0xaa, sizeof(scratch_table));
        int ro = oracle_sg_alloc_table(&scratch_table, 200, 0x1234);
        scratch_table_copy = scratch_table;
        save_env();

        env_reset();
        kmalloc_fail_after = fail;
        memset(&scratch_table, 0xaa, sizeof(scratch_table));
        int rr = sg_alloc_table(&scratch_table, 200, 0x1234);
        check_int("sg_alloc_table failure return", ro, rr);
        check_mem("sg_alloc_table failure header", &scratch_table_copy, &scratch_table, sizeof(scratch_table));
        check_env("sg_alloc_table failure");
    }
}

// Exercise __sg_alloc_table/__sg_free_table directly, including a caller-owned
// first chunk and caller-supplied allocation/free callbacks.
static void test_generic_alloc_free_table(void)
{
    struct testcase {
        unsigned int nents, max_ents, first_entries;
        int use_first;
    } cases[] = {
        {5, 4, 5, 1},
        {10, 4, 5, 1},
        {9, 4, 0, 0},
        {2, 3, 2, 1},
    };
    for (size_t ci = 0; ci < ARRAY_SIZE(cases); ci++) {
        env_reset();
        memset(scratch_sg, 0xcc, sizeof(scratch_sg));
        memset(&scratch_table, 0xaa, sizeof(scratch_table));
        struct scatterlist *first = cases[ci].use_first ? scratch_sg : (void *)0;
        int ro = oracle___sg_alloc_table(&scratch_table, cases[ci].nents,
                                         cases[ci].max_ents, first,
                                         cases[ci].first_entries, 0x321,
                                         test_alloc_fn);
        oracle___sg_free_table(&scratch_table, cases[ci].max_ents,
                               cases[ci].first_entries, test_free_fn,
                               scratch_table.orig_nents);
        scratch_table_copy = scratch_table;
        memcpy(scratch_sg_copy, scratch_sg, sizeof(scratch_sg));
        save_env();

        env_reset();
        memset(scratch_sg, 0xcc, sizeof(scratch_sg));
        memset(&scratch_table, 0xaa, sizeof(scratch_table));
        first = cases[ci].use_first ? scratch_sg : (void *)0;
        int rr = __sg_alloc_table(&scratch_table, cases[ci].nents,
                                  cases[ci].max_ents, first,
                                  cases[ci].first_entries, 0x321,
                                  test_alloc_fn);
        __sg_free_table(&scratch_table, cases[ci].max_ents,
                        cases[ci].first_entries, test_free_fn,
                        scratch_table.orig_nents);
        check_int("__sg_alloc_table return", ro, rr);
        check_mem("__sg_alloc_table header", &scratch_table_copy, &scratch_table, sizeof(scratch_table));
        check_mem("first chunk after generic free", scratch_sg_copy, scratch_sg, sizeof(scratch_sg));
        check_env("generic table");
    }
}

// Prepare a deterministic array of page pointers.  Pattern values are frame
// numbers, which deliberately include holes for merge/chunk boundary tests.
static unsigned int setup_page_pattern(const unsigned int *pattern, unsigned int n)
{
    for (unsigned int i = 0; i < n; i++) {
        unsigned int order = 0;
        (void)order;
        // Frames are individually reserved rather than allocated through the
        // alloc_pages extern; this is input construction, not object behavior.
        if (frame_is_free(pattern[i]))
            frame_mark(pattern[i], 1);
        memset(frame_addr(pattern[i]), 0, PAGE_SIZE);
        scratch_page_array[i] = page_from_frame(pattern[i]);
    }
    return n;
}

static void test_table_from_pages(void)
{
    static const unsigned int contiguous[] = {0, 1, 2, 3, 4, 5};
    static const unsigned int holes[] = {0, 1, 2, 5, 6, 9, 12, 13};
    struct testcase {
        const unsigned int *pattern;
        unsigned int n, offset, max_segment;
        unsigned long size;
    } cases[] = {
        {contiguous, 6, 100, 3 * 4096, 6000},
        {holes, 8, 37, 2 * 4096, 9000},
        {holes, 8, 0, 4096, 20000},
        {contiguous, 4, 511, 4096, 3000},
    };
    for (size_t ci = 0; ci < ARRAY_SIZE(cases); ci++) {
        env_reset();
        setup_page_pattern(cases[ci].pattern, cases[ci].n);
        memset(&scratch_table, 0xaa, sizeof(scratch_table));
        int ro = oracle_sg_alloc_table_from_pages_segment(&scratch_table,
                    scratch_page_array, cases[ci].n, cases[ci].offset,
                    cases[ci].size, cases[ci].max_segment, 0x888);
        oracle_sg_free_table(&scratch_table);
        scratch_table_copy = scratch_table;
        save_env();

        env_reset();
        setup_page_pattern(cases[ci].pattern, cases[ci].n);
        memset(&scratch_table, 0xaa, sizeof(scratch_table));
        int rr = sg_alloc_table_from_pages_segment(&scratch_table,
                    scratch_page_array, cases[ci].n, cases[ci].offset,
                    cases[ci].size, cases[ci].max_segment, 0x888);
        sg_free_table(&scratch_table);
        check_int("table_from_pages return", ro, rr);
        check_mem("table_from_pages header", &scratch_table_copy, &scratch_table, sizeof(scratch_table));
        check_env("table_from_pages");
    }

    // Invalid max_segment: WARN is object-empty but the condition still must
    // produce -EINVAL without allocator interaction.
    env_reset();
    setup_page_pattern(contiguous, 2);
    memset(&scratch_table, 0xaa, sizeof(scratch_table));
    int ro = oracle_sg_alloc_table_from_pages_segment(&scratch_table,
                scratch_page_array, 2, 0, 100, 100, 0x888);
    scratch_table_copy = scratch_table;
    save_env();
    env_reset();
    setup_page_pattern(contiguous, 2);
    memset(&scratch_table, 0xaa, sizeof(scratch_table));
    int rr = sg_alloc_table_from_pages_segment(&scratch_table,
                scratch_page_array, 2, 0, 100, 100, 0x888);
    check_int("table_from_pages invalid return", ro, rr);
    check_mem("table_from_pages invalid header", &scratch_table_copy, &scratch_table, sizeof(scratch_table));
    check_env("table_from_pages invalid");
}

// Two-stage append-table construction exercises merging into the previous
// entry, total_nents accounting, chain allocation, and final end marking.
static void test_append_table(void)
{
    static const unsigned int pattern[] = {0, 1, 2, 3, 5, 6, 7, 8, 10, 11, 12, 13};
    env_reset();
    setup_page_pattern(pattern, 12);
    memset(&scratch_append, 0, sizeof(scratch_append));
    int ro1 = oracle_sg_alloc_append_table_from_pages(&scratch_append,
                scratch_page_array, 4, 100, 3000, 3 * 4096, 4, 0x888);
    int ro2 = oracle_sg_alloc_append_table_from_pages(&scratch_append,
                scratch_page_array + 4, 8, 0, 10000, 3 * 4096, 0, 0x888);
    scratch_append_copy = scratch_append;
    save_env();

    env_reset();
    setup_page_pattern(pattern, 12);
    memset(&scratch_append, 0, sizeof(scratch_append));
    int rr1 = sg_alloc_append_table_from_pages(&scratch_append,
                scratch_page_array, 4, 100, 3000, 3 * 4096, 4, 0x888);
    int rr2 = sg_alloc_append_table_from_pages(&scratch_append,
                scratch_page_array + 4, 8, 0, 10000, 3 * 4096, 0, 0x888);
    check_int("append first return", ro1, rr1);
    check_int("append second return", ro2, rr2);
    check_mem("append header", &scratch_append_copy, &scratch_append, sizeof(scratch_append));
    check_env("append table");
}

// sgl_alloc_order family, including chainable sizing, nonzero orders, partial
// allocation failure, and all free wrappers.
static void test_sgl_alloc_free(void)
{
    struct testcase {
        unsigned long long length;
        unsigned int order;
        bool chainable;
        int fail_after;
    } cases[] = {
        {1, 0, false, -1},
        {4096, 0, false, -1},
        {4097, 0, true, -1},
        {3 * 4096 + 17, 0, false, -1},
        {8192, 1, false, -1},
        {20000, 1, true, -1},
        {3 * 4096 + 1, 0, false, 1},
    };
    for (size_t ci = 0; ci < ARRAY_SIZE(cases); ci++) {
        unsigned int no = 0, nr = 0;
        env_reset();
        alloc_pages_fail_after = cases[ci].fail_after;
        struct scatterlist *po = oracle_sgl_alloc_order(cases[ci].length,
                    cases[ci].order, cases[ci].chainable, 0x444, &no);
        if (po)
            oracle_sgl_free_order(po, (int)cases[ci].order);
        save_env();
        void *oracle_ptr = po;

        env_reset();
        alloc_pages_fail_after = cases[ci].fail_after;
        struct scatterlist *pr = sgl_alloc_order(cases[ci].length,
                    cases[ci].order, cases[ci].chainable, 0x444, &nr);
        if (pr)
            sgl_free_order(pr, (int)cases[ci].order);
        check_ptr("sgl_alloc_order pointer", oracle_ptr, pr);
        check_int("sgl_alloc_order nent", no, nr);
        check_env("sgl_alloc_order");
    }

    // sgl_alloc/sgl_free exact delegation.
    unsigned int no = 0, nr = 0;
    env_reset();
    struct scatterlist *po = oracle_sgl_alloc(5000, 0x444, &no);
    if (po)
        oracle_sgl_free(po);
    save_env();
    env_reset();
    struct scatterlist *pr = sgl_alloc(5000, 0x444, &nr);
    if (pr)
        sgl_free(pr);
    check_ptr("sgl_alloc pointer", po, pr);
    check_int("sgl_alloc nent", no, nr);
    check_env("sgl_alloc");
}

// Page iterator traversal.  Record every iterator control block and return
// value so both width-sensitive page-count arithmetic and chain traversal are
// compared exactly.
static void test_page_iterators(void)
{
    struct testcase {
        unsigned int off0, len0, dma0;
        unsigned int off1, len1, dma1;
        unsigned long pgoffset;
    } cases[] = {
        {100, 8000, 8100, 20, 5000, 1000, 0},
        {0, 4096, 4096, 0, 4096, 4096, 1},
        {0xfffff000U, 0x1001U, 0x1001U, 10, 100, 100, 0},
        {100, 100, 8192, 0, 8192, 100, 2},
    };
    for (size_t ci = 0; ci < ARRAY_SIZE(cases); ci++) {
        unsigned char log_o[24 * (sizeof(struct sg_page_iter) + 2)];
        unsigned char log_r[sizeof(log_o)];
        size_t poso = 0, posr = 0;

        env_reset();
        memset(scratch_sg, 0, sizeof(scratch_sg));
        int f0 = alloc_frames(2);
        sg_fill_entry(&scratch_sg[0], page_from_frame((unsigned)f0), cases[ci].off0, cases[ci].len0, cases[ci].dma0);
        sg_fill_entry(&scratch_sg[1], page_from_frame((unsigned)f0 + 2), cases[ci].off1, cases[ci].len1, cases[ci].dma1);
        scratch_sg[1].page_link |= SG_END;
        struct sg_page_iter pit;
        oracle___sg_page_iter_start(&pit, scratch_sg, 2, cases[ci].pgoffset);
        for (int k = 0; k < 20; k++) {
            bool v = oracle___sg_page_iter_next(&pit);
            memcpy(log_o + poso, &v, 1); poso++;
            memcpy(log_o + poso, &pit, sizeof(pit)); poso += sizeof(pit);
            if (!v)
                break;
        }
        save_env();

        env_reset();
        memset(scratch_sg, 0, sizeof(scratch_sg));
        f0 = alloc_frames(2);
        sg_fill_entry(&scratch_sg[0], page_from_frame((unsigned)f0), cases[ci].off0, cases[ci].len0, cases[ci].dma0);
        sg_fill_entry(&scratch_sg[1], page_from_frame((unsigned)f0 + 2), cases[ci].off1, cases[ci].len1, cases[ci].dma1);
        scratch_sg[1].page_link |= SG_END;
        __sg_page_iter_start(&pit, scratch_sg, 2, cases[ci].pgoffset);
        for (int k = 0; k < 20; k++) {
            bool v = __sg_page_iter_next(&pit);
            memcpy(log_r + posr, &v, 1); posr++;
            memcpy(log_r + posr, &pit, sizeof(pit)); posr += sizeof(pit);
            if (!v)
                break;
        }
        check_int("page iterator log length", (long long)poso, (long long)posr);
        check_mem("page iterator log", log_o, log_r, poso < posr ? poso : posr);
        check_env("page iterator");

        // DMA iterator on the same entries.
        memset(log_o, 0, sizeof(log_o));
        memset(log_r, 0, sizeof(log_r));
        poso = posr = 0;
        env_reset();
        memset(scratch_sg, 0, sizeof(scratch_sg));
        f0 = alloc_frames(2);
        sg_fill_entry(&scratch_sg[0], page_from_frame((unsigned)f0), cases[ci].off0, cases[ci].len0, cases[ci].dma0);
        sg_fill_entry(&scratch_sg[1], page_from_frame((unsigned)f0 + 2), cases[ci].off1, cases[ci].len1, cases[ci].dma1);
        scratch_sg[1].page_link |= SG_END;
        struct sg_dma_page_iter dit;
        oracle___sg_page_iter_start(&dit.base, scratch_sg, 2, cases[ci].pgoffset);
        for (int k = 0; k < 20; k++) {
            bool v = oracle___sg_page_iter_dma_next(&dit);
            memcpy(log_o + poso, &v, 1); poso++;
            memcpy(log_o + poso, &dit, sizeof(dit)); poso += sizeof(dit);
            if (!v)
                break;
        }
        save_env();
        env_reset();
        memset(scratch_sg, 0, sizeof(scratch_sg));
        f0 = alloc_frames(2);
        sg_fill_entry(&scratch_sg[0], page_from_frame((unsigned)f0), cases[ci].off0, cases[ci].len0, cases[ci].dma0);
        sg_fill_entry(&scratch_sg[1], page_from_frame((unsigned)f0 + 2), cases[ci].off1, cases[ci].len1, cases[ci].dma1);
        scratch_sg[1].page_link |= SG_END;
        __sg_page_iter_start(&dit.base, scratch_sg, 2, cases[ci].pgoffset);
        for (int k = 0; k < 20; k++) {
            bool v = __sg_page_iter_dma_next(&dit);
            memcpy(log_r + posr, &v, 1); posr++;
            memcpy(log_r + posr, &dit, sizeof(dit)); posr += sizeof(dit);
            if (!v)
                break;
        }
        check_int("dma iterator log length", (long long)poso, (long long)posr);
        check_mem("dma iterator log", log_o, log_r, poso < posr ? poso : posr);
        check_env("dma iterator");
    }
}


// Construct a two-entry scatterlist over four contiguous backing frames.
// Both entries cross page boundaries, so mapping iteration exercises page
// advancement, nonzero initial offsets, and partial-page lengths.
static void setup_copy_scenario(void)
{
    env_reset();
    int base = alloc_frames(2);
    fill_pattern(frame_addr((unsigned int)base), 4 * PAGE_SIZE, 0x12345678U);
    memset(scratch_sg, 0, sizeof(scratch_sg));
    sg_fill_entry(&scratch_sg[0], page_from_frame((unsigned int)base), 100, 8000, 8000);
    sg_fill_entry(&scratch_sg[1], page_from_frame((unsigned int)base + 2), 20, 3000, 3000);
    scratch_sg[1].page_link |= SG_END;
    memset(linear_a, 0, sizeof(linear_a));
    fill_pattern(linear_b, sizeof(linear_b), 0x90abcdefU);
}

// Copy/zero wrappers and direct sg_copy_buffer, with skip and partial-length
// combinations.  Full arena comparison catches both direction and zero-fill
// differences; linear snapshots catch bytes copied out.
static void test_copy_and_zero(void)
{
    struct testcase {
        size_t len;
        long skip;
    } cases[] = {
        {0, 0}, {1, 0}, {37, 0}, {4096, 0}, {6000, 37},
        {9000, 100}, {12000, 0}, {2000, 7000}, {64, 12000},
    };
    for (size_t ci = 0; ci < ARRAY_SIZE(cases); ci++) {
        // To linear buffer.
        setup_copy_scenario();
        size_t ro = oracle_sg_pcopy_to_buffer(scratch_sg, 2, linear_a,
                                              cases[ci].len, cases[ci].skip);
        memcpy(linear_copy, linear_a, sizeof(linear_a));
        save_env();
        setup_copy_scenario();
        size_t rr = sg_pcopy_to_buffer(scratch_sg, 2, linear_a,
                                       cases[ci].len, cases[ci].skip);
        check_int("pcopy_to return", (long long)ro, (long long)rr);
        check_mem("pcopy_to linear", linear_copy, linear_a, sizeof(linear_a));
        check_env("pcopy_to");

        // From linear buffer.
        setup_copy_scenario();
        ro = oracle_sg_pcopy_from_buffer(scratch_sg, 2, linear_b,
                                         cases[ci].len, cases[ci].skip);
        save_env();
        setup_copy_scenario();
        rr = sg_pcopy_from_buffer(scratch_sg, 2, linear_b,
                                  cases[ci].len, cases[ci].skip);
        check_int("pcopy_from return", (long long)ro, (long long)rr);
        check_env("pcopy_from");

        // Zeroing.
        setup_copy_scenario();
        ro = oracle_sg_zero_buffer(scratch_sg, 2, cases[ci].len, cases[ci].skip);
        save_env();
        setup_copy_scenario();
        rr = sg_zero_buffer(scratch_sg, 2, cases[ci].len, cases[ci].skip);
        check_int("zero_buffer return", (long long)ro, (long long)rr);
        check_env("zero_buffer");
    }

    // Call the nonskip wrappers and the direct exported dispatcher at least
    // once through their public ABI.
    setup_copy_scenario();
    size_t ro1 = oracle_sg_copy_to_buffer(scratch_sg, 2, linear_a, 5000);
    size_t ro2 = oracle_sg_copy_buffer(scratch_sg, 2, linear_a, 500, 100, false);
    size_t ro3 = oracle_sg_copy_from_buffer(scratch_sg, 2, linear_b, 5000);
    memcpy(linear_copy, linear_a, sizeof(linear_a));
    save_env();
    setup_copy_scenario();
    size_t rr1 = sg_copy_to_buffer(scratch_sg, 2, linear_a, 5000);
    size_t rr2 = sg_copy_buffer(scratch_sg, 2, linear_a, 500, 100, false);
    size_t rr3 = sg_copy_from_buffer(scratch_sg, 2, linear_b, 5000);
    check_int("copy_to wrapper", (long long)ro1, (long long)rr1);
    check_int("copy_buffer direct", (long long)ro2, (long long)rr2);
    check_int("copy_from wrapper", (long long)ro3, (long long)rr3);
    check_mem("copy wrapper linear", linear_copy, linear_a, sizeof(linear_a));
    check_env("copy wrappers");
}

static void append_miter_log(unsigned char *log, size_t *pos,
                             const struct sg_mapping_iter *miter, bool ret)
{
    memcpy(log + *pos, &ret, 1);
    (*pos)++;
    memcpy(log + *pos, miter, sizeof(*miter));
    *pos += sizeof(*miter);
}

// Manual mapping-iterator operation sequence.  Atomic mode exercises the
// %gs preempt-count and current->pagefault_disabled compositions in addition
// to page positioning and consumed-byte accounting.
static void test_manual_miter(void)
{
    static const unsigned int flag_cases[] = {
        SG_MITER_LOCAL | SG_MITER_TO_SG,
        SG_MITER_ATOMIC | SG_MITER_TO_SG,
        SG_MITER_FROM_SG,
    };
    for (size_t fi = 0; fi < ARRAY_SIZE(flag_cases); fi++) {
        unsigned char log_o[16 * (sizeof(struct sg_mapping_iter) + 1)];
        unsigned char log_r[sizeof(log_o)];
        size_t po = 0, pr = 0;

        setup_copy_scenario();
        struct sg_mapping_iter miter;
        memset(&miter, 0xa5, sizeof(miter));
        oracle_sg_miter_start(&miter, scratch_sg, 2, flag_cases[fi]);
        append_miter_log(log_o, &po, &miter, true);
        bool v = oracle_sg_miter_skip(&miter, 137);
        append_miter_log(log_o, &po, &miter, v);
        v = oracle_sg_miter_next(&miter);
        append_miter_log(log_o, &po, &miter, v);
        if (v && miter.addr) {
            memset(miter.addr, 0x5a, miter.length < 23 ? miter.length : 23);
            miter.consumed = miter.length / 2;
        }
        oracle_sg_miter_stop(&miter);
        append_miter_log(log_o, &po, &miter, true);
        v = oracle_sg_miter_next(&miter);
        append_miter_log(log_o, &po, &miter, v);
        oracle_sg_miter_stop(&miter);
        append_miter_log(log_o, &po, &miter, true);
        v = oracle_sg_miter_skip(&miter, 20000);
        append_miter_log(log_o, &po, &miter, v);
        memcpy(linear_copy, log_o, po);
        save_env();

        setup_copy_scenario();
        memset(&miter, 0xa5, sizeof(miter));
        sg_miter_start(&miter, scratch_sg, 2, flag_cases[fi]);
        append_miter_log(log_r, &pr, &miter, true);
        v = sg_miter_skip(&miter, 137);
        append_miter_log(log_r, &pr, &miter, v);
        v = sg_miter_next(&miter);
        append_miter_log(log_r, &pr, &miter, v);
        if (v && miter.addr) {
            memset(miter.addr, 0x5a, miter.length < 23 ? miter.length : 23);
            miter.consumed = miter.length / 2;
        }
        sg_miter_stop(&miter);
        append_miter_log(log_r, &pr, &miter, true);
        v = sg_miter_next(&miter);
        append_miter_log(log_r, &pr, &miter, v);
        sg_miter_stop(&miter);
        append_miter_log(log_r, &pr, &miter, true);
        v = sg_miter_skip(&miter, 20000);
        append_miter_log(log_r, &pr, &miter, v);
        check_int("manual miter log length", (long long)po, (long long)pr);
        check_mem("manual miter log", linear_copy, log_r, po < pr ? po : pr);
        check_env("manual miter");
    }
}


// Reset the caller-visible scatterlist extraction area and table.  The large
// scratch area includes the decanted page-pointer tail used by extract_user.
static void setup_extract_base(unsigned int initial_nents)
{
    env_reset();
    memset(scratch_sg, 0xa5, sizeof(scratch_sg));
    memset(&scratch_table, 0, sizeof(scratch_table));
    memset(&scratch_iter, 0, sizeof(scratch_iter));
    scratch_table.sgl = scratch_sg;
    scratch_table.nents = initial_nents;
    scratch_table.orig_nents = initial_nents;
    scratch_iter.count = 100000;
}

static void finish_extract_case(const char *name, long ro, long rr, size_t sg_words)
{
    check_int("extract return", ro, rr);
    check_mem("extract iter", &scratch_iter_copy, &scratch_iter, sizeof(scratch_iter));
    check_mem("extract table", &scratch_table_copy, &scratch_table, sizeof(scratch_table));
    check_mem("extract sg area", scratch_sg_copy, scratch_sg, sg_words);
    check_env(name);
}

#define RUN_EXTRACT_CASE(sg_bytes)                                             \
    do {                                                                       \
        scratch_iter_copy = scratch_iter;                                      \
        scratch_table_copy = scratch_table;                                    \
        memcpy(scratch_sg_copy, scratch_sg, sizeof(scratch_sg));               \
        save_env();                                                            \
        long rr__ = extract_iter_to_sg(&scratch_iter, maxsize, &scratch_table, \
                                       sg_max, flags);                         \
        finish_extract_case("extract", ro, rr__, (sg_bytes));                  \
    } while (0)

// Unsupported iterator type: exact -EIO, printk format/arguments, and no table
// mutation.  WARN_ON_ONCE is object-empty in the active configuration.
static void test_extract_unsupported(void)
{
    setup_extract_base(0);
    scratch_iter.iter_type = 6;
    long ro = oracle_extract_iter_to_sg(&scratch_iter, 100, &scratch_table, 4, 0);
    scratch_iter_copy = scratch_iter;
    scratch_table_copy = scratch_table;
    memcpy(scratch_sg_copy, scratch_sg, sizeof(scratch_sg));
    save_env();
    setup_extract_base(0);
    scratch_iter.iter_type = 6;
    long rr = extract_iter_to_sg(&scratch_iter, 100, &scratch_table, 4, 0);
    check_int("unsupported extract return", ro, rr);
    check_mem("unsupported iter", &scratch_iter_copy, &scratch_iter, sizeof(scratch_iter));
    check_mem("unsupported table", &scratch_table_copy, &scratch_table, sizeof(scratch_table));
    check_mem("unsupported sg", scratch_sg_copy, scratch_sg, 8 * sizeof(struct scatterlist));
    check_env("unsupported extract");
}

// BVEC extraction over mixed page/offset/length vectors, including nonzero
// starting offset and sg_max truncation.
static void test_extract_bvec(void)
{
    struct testcase {
        size_t maxsize;
        unsigned int sg_max;
        size_t start;
    } cases[] = {
        {20000, 8, 0}, {1000, 8, 0}, {5000, 2, 0},
        {20000, 8, 500}, {20000, 8, 1200}, {0, 8, 0}, {100, 0, 0},
    };
    for (size_t ci = 0; ci < ARRAY_SIZE(cases); ci++) {
        size_t maxsize = cases[ci].maxsize;
        unsigned int sg_max = cases[ci].sg_max;
        unsigned int flags = 0x11;
        setup_extract_base(0);
        for (unsigned int f = 0; f < 8; f++)
            frame_mark(f, 1);
        memset(scratch_bvec, 0, sizeof(scratch_bvec));
        scratch_bvec[0].bv_page = page_from_frame(0); scratch_bvec[0].bv_len = 1000; scratch_bvec[0].bv_offset = 10;
        scratch_bvec[1].bv_page = page_from_frame(2); scratch_bvec[1].bv_len = 9000; scratch_bvec[1].bv_offset = 20;
        scratch_bvec[2].bv_page = page_from_frame(5); scratch_bvec[2].bv_len = 100; scratch_bvec[2].bv_offset = 0;
        scratch_iter.iter_type = ITER_BVEC;
        scratch_iter.iov_offset = cases[ci].start;
        scratch_iter.union_ptr = scratch_bvec;
        scratch_iter.final_word = 3;
        long ro = oracle_extract_iter_to_sg(&scratch_iter, maxsize, &scratch_table, sg_max, flags);
        scratch_iter_copy = scratch_iter;
        scratch_table_copy = scratch_table;
        memcpy(scratch_sg_copy, scratch_sg, sizeof(scratch_sg));
        save_env();

        setup_extract_base(0);
        for (unsigned int f = 0; f < 8; f++)
            frame_mark(f, 1);
        memset(scratch_bvec, 0, sizeof(scratch_bvec));
        scratch_bvec[0].bv_page = page_from_frame(0); scratch_bvec[0].bv_len = 1000; scratch_bvec[0].bv_offset = 10;
        scratch_bvec[1].bv_page = page_from_frame(2); scratch_bvec[1].bv_len = 9000; scratch_bvec[1].bv_offset = 20;
        scratch_bvec[2].bv_page = page_from_frame(5); scratch_bvec[2].bv_len = 100; scratch_bvec[2].bv_offset = 0;
        scratch_iter.iter_type = ITER_BVEC;
        scratch_iter.iov_offset = cases[ci].start;
        scratch_iter.union_ptr = scratch_bvec;
        scratch_iter.final_word = 3;
        long rr = extract_iter_to_sg(&scratch_iter, maxsize, &scratch_table, sg_max, flags);
        check_int("bvec extract return", ro, rr);
        check_mem("bvec iter", &scratch_iter_copy, &scratch_iter, sizeof(scratch_iter));
        check_mem("bvec table", &scratch_table_copy, &scratch_table, sizeof(scratch_table));
        check_mem("bvec sg", scratch_sg_copy, scratch_sg, 12 * sizeof(struct scatterlist));
        check_env("bvec extract");
    }
}

// KVEC extraction over direct-map storage and a vmalloc-mapped page.
static void test_extract_kvec(void)
{
    struct testcase { size_t maxsize; unsigned int sg_max; size_t start; } cases[] = {
        {12000, 8, 0}, {3000, 2, 0}, {12000, 8, 500}, {500, 8, 4900},
    };
    for (size_t ci = 0; ci < ARRAY_SIZE(cases); ci++) {
        size_t maxsize = cases[ci].maxsize;
        unsigned int sg_max = cases[ci].sg_max;
        unsigned int flags = 0x21;
        #define SETUP_KVEC() do { \
            setup_extract_base(0); \
            int base = alloc_frames(2); \
            int vf = alloc_frames(0); \
            memset(scratch_kvec, 0, sizeof(scratch_kvec)); \
            scratch_kvec[0].iov_base = (unsigned char *)frame_addr((unsigned int)base) + 100; \
            scratch_kvec[0].iov_len = 5000; \
            scratch_kvec[1].iov_base = vmalloc_area + 37; \
            scratch_kvec[1].iov_len = 3000; \
            vmalloc_page_map[0] = page_from_frame((unsigned int)vf); \
            scratch_iter.iter_type = ITER_KVEC; \
            scratch_iter.iov_offset = cases[ci].start; \
            scratch_iter.union_ptr = scratch_kvec; \
            scratch_iter.final_word = 2; \
        } while (0)
        SETUP_KVEC();
        long ro = oracle_extract_iter_to_sg(&scratch_iter, maxsize, &scratch_table, sg_max, flags);
        scratch_iter_copy = scratch_iter;
        scratch_table_copy = scratch_table;
        memcpy(scratch_sg_copy, scratch_sg, sizeof(scratch_sg));
        save_env();
        SETUP_KVEC();
        long rr = extract_iter_to_sg(&scratch_iter, maxsize, &scratch_table, sg_max, flags);
        check_int("kvec extract return", ro, rr);
        check_mem("kvec iter", &scratch_iter_copy, &scratch_iter, sizeof(scratch_iter));
        check_mem("kvec table", &scratch_table_copy, &scratch_table, sizeof(scratch_table));
        check_mem("kvec sg", scratch_sg_copy, scratch_sg, 12 * sizeof(struct scatterlist));
        check_env("kvec extract");
        #undef SETUP_KVEC
    }
}

// UBUF/IOVEC extraction through the shared extraction-page extern: success,
// multiple rounds, sg_max clipping, and failure cleanup/unpin ordering.
static void test_extract_user(void)
{
    struct testcase {
        unsigned int type;
        size_t maxsize;
        unsigned int sg_max;
        struct extract_step steps[3];
        unsigned int nsteps;
        unsigned int initial_nents;
    } cases[] = {
        {ITER_UBUF, 10000, 8, {{7000, 100, 10}, {3000, 0, 12}}, 2, 0},
        {ITER_IOVEC, 5000, 8, {{2000, 3900, 10}, {3000, 0, 13}}, 2, 0},
        {ITER_UBUF, 2500, 8, {{7000, 100, 10}}, 1, 0},
        {ITER_UBUF, 10000, 1, {{7000, 100, 10}}, 1, 0},
        {ITER_UBUF, 10000, 8, {{2000, 3900, 10}, {-12, 0, 13}}, 2, 0},
        {ITER_IOVEC, 10000, 8, {{0, 0, 10}}, 1, 1},
    };
    for (size_t ci = 0; ci < ARRAY_SIZE(cases); ci++) {
        size_t maxsize = cases[ci].maxsize;
        unsigned int sg_max = cases[ci].sg_max;
        unsigned int flags = 0x33;
        #define SETUP_USER() do { \
            setup_extract_base(cases[ci].initial_nents); \
            for (unsigned int f = 8; f < 24; f++) \
                frame_mark(f, 1); \
            extract_nsteps = cases[ci].nsteps; \
            for (unsigned int si = 0; si < cases[ci].nsteps; si++) \
                extract_steps[si] = cases[ci].steps[si]; \
            scratch_iter.iter_type = cases[ci].type; \
            scratch_iter.iov_offset = 0; \
        } while (0)
        SETUP_USER();
        long ro = oracle_extract_iter_to_sg(&scratch_iter, maxsize, &scratch_table, sg_max, flags);
        scratch_iter_copy = scratch_iter;
        scratch_table_copy = scratch_table;
        memcpy(scratch_sg_copy, scratch_sg, sizeof(scratch_sg));
        save_env();
        SETUP_USER();
        long rr = extract_iter_to_sg(&scratch_iter, maxsize, &scratch_table, sg_max, flags);
        check_int("user extract return", ro, rr);
        check_mem("user iter", &scratch_iter_copy, &scratch_iter, sizeof(scratch_iter));
        check_mem("user table", &scratch_table_copy, &scratch_table, sizeof(scratch_table));
        check_mem("user sg", scratch_sg_copy, scratch_sg, 40 * sizeof(struct scatterlist));
        check_env("user extract");
        #undef SETUP_USER
    }
}

static void folio_set_order(void *folio, unsigned int order)
{
    uint64_t *slot = folio;
    slot[0] = order ? (1ULL << 6) : 0;
    if (order)
        *(uint64_t *)((unsigned char *)folio + 64) = order;
}

// FOLIOQ extraction across normal/high-order folios and segment boundaries.
static void test_extract_folioq(void)
{
    struct testcase {
        size_t maxsize;
        unsigned int sg_max;
        size_t start_offset;
        unsigned int start_slot;
    } cases[] = {
        {20000, 8, 0, 0}, {5000, 8, 100, 0}, {20000, 2, 0, 0},
        {20000, 8, 0, 31}, {1000, 8, 4000, 0},
    };
    for (size_t ci = 0; ci < ARRAY_SIZE(cases); ci++) {
        size_t maxsize = cases[ci].maxsize;
        unsigned int sg_max = cases[ci].sg_max;
        unsigned int flags = 0x44;
        #define SETUP_FOLIOQ() do { \
            setup_extract_base(0); \
            for (unsigned int f = 0; f < 10; f++) \
                frame_mark(f, 1); \
            memset(scratch_fq, 0, sizeof(scratch_fq)); \
            void *small0 = page_from_frame(0); \
            void *large1 = page_from_frame(2); \
            void *small4 = page_from_frame(4); \
            void *small5 = page_from_frame(5); \
            folio_set_order(small0, 0); \
            folio_set_order(large1, 1); \
            folio_set_order(small4, 0); \
            folio_set_order(small5, 0); \
            scratch_fq[0].folios[0] = small0; scratch_fq[0].orders[0] = 0; \
            scratch_fq[0].folios[1] = large1; scratch_fq[0].orders[1] = 1; \
            scratch_fq[0].folios[30] = small5; scratch_fq[0].orders[30] = 0; \
            scratch_fq[0].next = &scratch_fq[1]; \
            scratch_fq[1].folios[0] = small4; scratch_fq[1].orders[0] = 0; \
            scratch_iter.iter_type = ITER_FOLIOQ; \
            scratch_iter.iov_offset = cases[ci].start_offset; \
            scratch_iter.union_ptr = &scratch_fq[0]; \
            scratch_iter.final_word = cases[ci].start_slot; \
        } while (0)
        SETUP_FOLIOQ();
        long ro = oracle_extract_iter_to_sg(&scratch_iter, maxsize, &scratch_table, sg_max, flags);
        scratch_iter_copy = scratch_iter;
        scratch_table_copy = scratch_table;
        memcpy(scratch_sg_copy, scratch_sg, sizeof(scratch_sg));
        save_env();
        SETUP_FOLIOQ();
        long rr = extract_iter_to_sg(&scratch_iter, maxsize, &scratch_table, sg_max, flags);
        check_int("folioq extract return", ro, rr);
        check_mem("folioq iter", &scratch_iter_copy, &scratch_iter, sizeof(scratch_iter));
        check_mem("folioq table", &scratch_table_copy, &scratch_table, sizeof(scratch_table));
        check_mem("folioq sg", scratch_sg_copy, scratch_sg, 12 * sizeof(struct scatterlist));
        check_env("folioq extract");
        #undef SETUP_FOLIOQ
    }
}

// XARRAY extraction through a shared leaf-node model.  Simple order-zero and
// order-one folios validate folio sizing, offset masking, xas retry checks,
// the inline slot-scanning continuation, and the RCU/preempt composition.
static void test_extract_xarray(void)
{
    struct testcase {
        size_t maxsize;
        unsigned int sg_max;
        unsigned long xarray_start;
        size_t iov_offset;
    } cases[] = {
        {12000, 8, 0, 0}, {5000, 8, 100, 50}, {12000, 2, 0, 0},
        {12000, 8, 3000, 500}, {300, 8, 0, 0}, {12000, 8, 4096, 0}, {20000, 8, 0, 0},
    };
    for (size_t ci = 0; ci < ARRAY_SIZE(cases); ci++) {
        size_t maxsize = cases[ci].maxsize;
        unsigned int sg_max = cases[ci].sg_max;
        unsigned int flags = 0x55;
        #define SETUP_XARRAY() do { \
            setup_extract_base(0); \
            for (unsigned int f = 0; f < 10; f++) \
                frame_mark(f, 1); \
            void *f0 = page_from_frame(0); \
            void *f2 = page_from_frame(2); \
            void *f4 = page_from_frame(4); \
            folio_set_order(f0, 0); \
            folio_set_order(f2, 1); \
            folio_set_order(f4, 0); \
            shared_xa_node.shift = 0; \
            shared_xa_node.slots[0] = f0; \
            shared_xa_node.slots[1] = f2; \
            shared_xa_node.slots[2] = f4; \
            scratch_iter.iter_type = ITER_XARRAY; \
            scratch_iter.iov_offset = cases[ci].iov_offset; \
            scratch_iter.union_ptr = shared_xarray_storage; \
            scratch_iter.final_word = cases[ci].xarray_start; \
        } while (0)
        SETUP_XARRAY();
        long ro = oracle_extract_iter_to_sg(&scratch_iter, maxsize, &scratch_table, sg_max, flags);
        scratch_iter_copy = scratch_iter;
        scratch_table_copy = scratch_table;
        memcpy(scratch_sg_copy, scratch_sg, sizeof(scratch_sg));
        save_env();
        SETUP_XARRAY();
        long rr = extract_iter_to_sg(&scratch_iter, maxsize, &scratch_table, sg_max, flags);
        check_int("xarray extract return", ro, rr);
        check_mem("xarray iter", &scratch_iter_copy, &scratch_iter, sizeof(scratch_iter));
        check_mem("xarray table", &scratch_table_copy, &scratch_table, sizeof(scratch_table));
        check_mem("xarray sg", scratch_sg_copy, scratch_sg, 12 * sizeof(struct scatterlist));
        check_env("xarray extract");
        #undef SETUP_XARRAY
    }
}


// Zero-length DMA segmentation is outside the upstream API contract.  Both
// objects must nevertheless exhibit the same machine behavior: an unsigned
// hardware division exception, not a Rust panic path or a silent zero result.
static void test_dma_divide_by_zero_fault(void)
{
    int status_o = 0, status_r = 0;
    pid_t pid = fork();
    if (pid == 0) {
        env_reset();
        memset(scratch_sg, 0, sizeof(scratch_sg));
        int f0 = alloc_frames(0);
        sg_fill_entry(&scratch_sg[0], page_from_frame((unsigned int)f0), 0, 4096, 4096);
        scratch_sg[0].page_link |= SG_END;
        (void)oracle_sg_nents_for_dma(scratch_sg, 1, 0);
        _exit(0);
    }
    if (pid > 0)
        (void)waitpid(pid, &status_o, 0);

    pid = fork();
    if (pid == 0) {
        env_reset();
        memset(scratch_sg, 0, sizeof(scratch_sg));
        int f0 = alloc_frames(0);
        sg_fill_entry(&scratch_sg[0], page_from_frame((unsigned int)f0), 0, 4096, 4096);
        scratch_sg[0].page_link |= SG_END;
        (void)sg_nents_for_dma(scratch_sg, 1, 0);
        _exit(0);
    }
    if (pid > 0)
        (void)waitpid(pid, &status_r, 0);

    check_int("dma zero-divide wait status", status_o, status_r);
    check_int("dma zero-divide is SIGFPE", WIFSIGNALED(status_o) && WTERMSIG(status_o) == SIGFPE, 1);
}

// Width-sensitive sgl sizing overflow cases.  These return before allocation
// when the upstream 32-bit capacity check truncates, so they cannot loop or
// exhaust the harness pool.
static void test_sgl_size_overflow_edges(void)
{
    static const unsigned long long lengths[] = {
        0x100000000ULL,
        0xffffffff00000000ULL,
    };
    for (size_t i = 0; i < ARRAY_SIZE(lengths); i++) {
        unsigned int no = 0xaa, nr = 0xaa;
        env_reset();
        struct scatterlist *po = oracle_sgl_alloc_order(lengths[i], 0, false, 0x444, &no);
        save_env();
        env_reset();
        struct scatterlist *pr = sgl_alloc_order(lengths[i], 0, false, 0x444, &nr);
        check_ptr("sgl overflow pointer", po, pr);
        check_int("sgl overflow nent", no, nr);
        check_env("sgl overflow");
    }
}

int main(void)
{
    memory_model_init();
    if (vmemmap_base == 0) {
        fprintf(stderr, "memory model initialization failed\n");
        return 2;
    }

    test_basic_queries();
    test_chain_queries();
    test_init_functions();
    test_sg_alloc_table_matrix();
    test_generic_alloc_free_table();
    test_table_from_pages();
    test_append_table();
    test_sgl_alloc_free();
    test_sgl_size_overflow_edges();
    test_dma_divide_by_zero_fault();
    test_page_iterators();
    test_copy_and_zero();
    test_manual_miter();
    test_extract_unsupported();
    test_extract_bvec();
    test_extract_kvec();
    test_extract_user();
    test_extract_folioq();
    test_extract_xarray();

    printf("scatterlist differential: checks=%llu failures=%llu\n", checks, failures);
    if (failures) {
        printf("RESULT: FAIL\n");
        return 1;
    }
    printf("RESULT: PASS\n");
    return 0;
}
