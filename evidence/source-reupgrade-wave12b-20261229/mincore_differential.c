// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential harness for mm/mincore.  It executes the exact
 * machine code in the renamed GCC oracle object and in the genuine Rust
 * object against a harness-controlled mm/vma/file/page-cache/pagewalk/usercopy
 * environment.  Validation-only tooling; neither the harness nor the
 * renamed/patched object copies participates in the kernel build.
 *
 * USER_PTR_MAX is a boot-time runtime constant in the kernel.  The outer
 * script patches the same movabs immediate byte-identically in both object
 * copies, preserving relocations, so access_ok boundary behavior is real
 * machine behavior rather than a harness substitute.
 */
#define _GNU_SOURCE
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sched.h>
#include <sys/wait.h>
#include <unistd.h>

#define PAGE_SIZE_C 4096UL
#define USER_PTR_LIMIT 0x00007ffffffff000UL
#define MAX_EVENTS 100000
#define MAX_VALUES 100000
#define MAX_XA 1024
#define LOW_START 0x0000001000000000UL

struct list_head {
    void *next;
    void *prev;
};

struct mm_walk {
    const void *ops;
    void *mm;
    void *pgd;
    void *vma;
    int action;
    bool no_vma;
    unsigned char *private;
};

struct mm_walk_ops {
    void *pgd_entry;
    void *p4d_entry;
    int (*pud_entry)(void *, unsigned long, unsigned long, struct mm_walk *);
    int (*pmd_entry)(void *, unsigned long, unsigned long, struct mm_walk *);
    void *pte_entry;
    int (*pte_hole)(unsigned long, unsigned long, int, struct mm_walk *);
    void *hugetlb_entry;
    void *test_walk;
    void *pre_vma;
    void *post_vma;
    void *install_pte;
    int walk_lock;
};

_Static_assert(sizeof(struct mm_walk) == 0x30, "mm_walk size");
_Static_assert(sizeof(struct mm_walk_ops) == 0x60, "mm_walk_ops size");

struct implementation {
    const char *name;
    uint64_t (*softleaf)(uint64_t pte);
    int (*unmapped_impl)(unsigned long addr, unsigned long end, void *vma, unsigned char *vec);
    int (*unmapped_cb)(unsigned long addr, unsigned long end, int depth, struct mm_walk *walk);
    int (*pte_range)(void *pmd, unsigned long addr, unsigned long end, struct mm_walk *walk);
    int (*pud_entry)(void *pud, unsigned long addr, unsigned long end, struct mm_walk *walk);
    int (*hugetlb)(void *pte, unsigned long hmask, unsigned long addr, unsigned long end, struct mm_walk *walk);
    long (*sys)(void *regs);
};

extern uint64_t oracle_softleaf_from_pte(uint64_t pte);
extern int oracle___mincore_unmapped_range(unsigned long, unsigned long, void *, unsigned char *);
extern int oracle_mincore_unmapped_range(unsigned long, unsigned long, int, struct mm_walk *);
extern int oracle_mincore_pte_range(void *, unsigned long, unsigned long, struct mm_walk *);
extern int oracle_mincore_pud_entry(void *, unsigned long, unsigned long, struct mm_walk *);
extern int oracle_mincore_hugetlb(void *, unsigned long, unsigned long, unsigned long, struct mm_walk *);
extern long oracle___x64_sys_mincore(void *regs);

extern uint64_t softleaf_from_pte(uint64_t pte);
extern int __mincore_unmapped_range(unsigned long, unsigned long, void *, unsigned char *);
extern int mincore_unmapped_range(unsigned long, unsigned long, int, struct mm_walk *);
extern int mincore_pte_range(void *, unsigned long, unsigned long, struct mm_walk *);
extern int mincore_pud_entry(void *, unsigned long, unsigned long, struct mm_walk *);
extern int mincore_hugetlb(void *, unsigned long, unsigned long, unsigned long, struct mm_walk *);
extern long __x64_sys_mincore(void *regs);

/* Byte-wise memory helpers are deliberate: kernel objects do not preserve
 * the userspace 16-byte stack ABI when calling harness externs, so avoiding
 * vectorized libc calls inside those externs keeps the host validation
 * environment from depending on irrelevant libc stack-alignment behavior.
 */
static void harness_zero(void *ptr, size_t len)
{
    volatile unsigned char *p = ptr;
    for (size_t i = 0; i < len; i++)
        p[i] = 0;
}

static void harness_fill(void *ptr, unsigned char value, size_t len)
{
    volatile unsigned char *p = ptr;
    for (size_t i = 0; i < len; i++)
        p[i] = value;
}

static void harness_copy(void *dst, const void *src, size_t len)
{
    volatile unsigned char *d = dst;
    const unsigned char *s = src;
    for (size_t i = 0; i < len; i++)
        d[i] = s[i];
}

/* ---- harness-controlled execution environment ------------------------- */

uint64_t const_current_task;
uint64_t __preempt_count;
void *kmalloc_caches[2][16];

enum event_code {
    EV_FILEMAP = 1,
    EV_FOLIO_PUT = 2,
    EV_PTE_LOCK = 3,
    EV_RAW_UNLOCK = 4,
    EV_PREEMPT_THUNK = 5,
    EV_WALK = 6,
    EV_MTREE = 7,
    EV_DOWN_READ = 8,
    EV_UP_READ = 9,
    EV_OWNER = 10,
    EV_PERMISSION = 11,
    EV_KMALLOC = 12,
    EV_KFREE = 13,
    EV_COPY_TO_USER = 14,
};

struct event {
    uint16_t code;
    uint64_t a;
    uint64_t b;
    uint64_t c;
};

static struct event events[MAX_EVENTS];
static uint32_t event_count;
static uint32_t event_overflow;

static void record_event(uint16_t code, uint64_t a, uint64_t b, uint64_t c)
{
    uint32_t n = __atomic_add_fetch(&event_count, 1, __ATOMIC_RELAXED) - 1;
    if (n < MAX_EVENTS) {
        events[n].code = code;
        events[n].a = a;
        events[n].b = b;
        events[n].c = c;
    } else {
        __atomic_store_n(&event_overflow, 1, __ATOMIC_RELAXED);
    }
}

static void raw_lock_impl(uint32_t *lock)
{
    uint32_t expected = 0;
    unsigned int spins = 0;

    for (;;) {
        if (__atomic_compare_exchange_n(lock, &expected, 1, true,
                                        __ATOMIC_ACQUIRE, __ATOMIC_RELAXED))
            return;
        expected = 0;
        if ((++spins & 0xff) == 0)
            sched_yield();
        else
            __asm__ __volatile__("pause" ::: "memory");
    }
}

/* Exact-size static backing objects at the ABI offsets used by the oracle. */
static unsigned char task_storage[0x500] __attribute__((aligned(64)));
static unsigned char mm_storage[0x200] __attribute__((aligned(64)));
static unsigned char vma_storage[0x100] __attribute__((aligned(64)));
static unsigned char file_storage[0x100] __attribute__((aligned(64)));
static unsigned char file2_storage[0x100] __attribute__((aligned(64)));
static unsigned char mnt_storage[0x40] __attribute__((aligned(64)));
static unsigned char mnt2_storage[0x40] __attribute__((aligned(64)));
static unsigned char inode_storage[0x20] __attribute__((aligned(64)));
static unsigned char inode2_storage[0x20] __attribute__((aligned(64)));
static unsigned char idmap_storage[0x20] __attribute__((aligned(64)));
static unsigned char idmap2_storage[0x20] __attribute__((aligned(64)));
static unsigned char tmp_storage[PAGE_SIZE_C] __attribute__((aligned(64)));
static unsigned char user_vec[8192] __attribute__((aligned(64)));
static uint64_t pte_table[512] __attribute__((aligned(4096)));
static uint32_t pte_ptl;
static uint64_t fake_pmd;
static void *xa_entries[MAX_XA];

#define NR_FOLIOS 8
static unsigned char folio_storage[NR_FOLIOS][0x80] __attribute__((aligned(64)));

static inline void wr64(void *base, size_t off, uint64_t value)
{
    uint64_t *p = (uint64_t *)((unsigned char *)base + off);
    *p = value;
}

static inline uint64_t rd64(const void *base, size_t off)
{
    const uint64_t *p = (const uint64_t *)((const unsigned char *)base + off);
    return *p;
}

static inline void wr32(void *base, size_t off, uint32_t value)
{
    uint32_t *p = (uint32_t *)((unsigned char *)base + off);
    *p = value;
}

static int fail_kmalloc;
static unsigned long copy_uncopied;
static void *scripted_vma;
static bool mtree_lookup_enabled = true;
static int owner_result;
static int permission_result;
static bool mutate_file_after_owner;
static bool permission_only_new_inode;
static bool pte_lock_fail;
static int walk_mode;
static int walk_error;
static uint64_t walk_pattern;
static unsigned long walk_call_count;

enum {
    WALK_NOOP = 0,
    WALK_HOLE = 1,
    WALK_PTE = 2,
    WALK_PATTERN = 3,
    WALK_ERROR = 4,
};

void *filemap_get_entry(void *mapping, unsigned long index)
{
    void *entry = index < MAX_XA ? xa_entries[index] : NULL;
    uint64_t tag = entry == NULL ? 0 : ((uintptr_t)entry & 1) ? 1 : 2;

    (void)mapping;
    record_event(EV_FILEMAP, index, tag, 0);
    return entry;
}

void __folio_put(void *folio)
{
    record_event(EV_FOLIO_PUT, 0, 0, 0);
    (void)folio;
}

void *pte_offset_map_lock(void *mm, void *pmd, unsigned long addr, void *ptlp)
{
    unsigned long index = (addr >> 12) & 511;

    (void)mm;
    (void)pmd;
    record_event(EV_PTE_LOCK, index, pte_lock_fail, 0);
    if (pte_lock_fail)
        return NULL;
    raw_lock_impl(&pte_ptl);
    *(void **)ptlp = &pte_ptl;
    return &pte_table[index];
}

void _raw_spin_unlock(void *lock)
{
    record_event(EV_RAW_UNLOCK, 0, 0, 0);
    __atomic_store_n((uint32_t *)lock, 0, __ATOMIC_RELEASE);
}

void preempt_schedule_thunk(void)
{
    record_event(EV_PREEMPT_THUNK, 0, 0, 0);
}

void *mtree_load(void *tree, unsigned long index)
{
    record_event(EV_MTREE, index - (scripted_vma ? rd64(scripted_vma, 0) : 0), mtree_lookup_enabled, 0);
    (void)tree;
    if (!mtree_lookup_enabled || !scripted_vma)
        return NULL;
    unsigned long start = rd64(scripted_vma, 0);
    unsigned long end = rd64(scripted_vma, 8);
    if (index < start || index >= end)
        return NULL;
    return scripted_vma;
}

void down_read(void *lock)
{
    record_event(EV_DOWN_READ, 0, 0, 0);
    (void)lock;
}

void up_read(void *lock)
{
    record_event(EV_UP_READ, 0, 0, 0);
    (void)lock;
}

bool inode_owner_or_capable(void *idmap, void *inode)
{
    record_event(EV_OWNER, (uint64_t)owner_result, 0, 0);
    if (mutate_file_after_owner) {
        /* Artificial but legal memory mutation across the extern boundary:
         * upstream reloads vma->vm_file, file_mnt_idmap(), and file_inode()
         * for the second permission expression rather than caching pointee
         * values across this call.
         */
        wr64(file_storage, 0x20, (uint64_t)(uintptr_t)inode2_storage);
        wr64(file_storage, 0x40, (uint64_t)(uintptr_t)mnt2_storage);
    }
    (void)idmap;
    (void)inode;
    return owner_result != 0;
}

int inode_permission(void *idmap, void *inode, int mask)
{
    int result = permission_result;

    if (permission_only_new_inode)
        result = inode == (void *)inode2_storage && idmap == (void *)idmap2_storage ? 0 : -13;
    record_event(EV_PERMISSION, (uint64_t)(int64_t)result, (uint32_t)mask,
                 inode == (void *)inode2_storage);
    (void)idmap;
    return result;
}

void *__kmalloc_cache_noprof(void *cache, uint32_t gfp, size_t size)
{
    record_event(EV_KMALLOC, size, gfp, 0);
    (void)cache;
    if (fail_kmalloc)
        return NULL;
    if (size > sizeof(tmp_storage))
        return NULL;
    harness_fill(tmp_storage, 0xa5, size);
    return tmp_storage;
}

void kfree(void *ptr)
{
    record_event(EV_KFREE, 0, 0, 0);
    (void)ptr;
}

unsigned long _copy_to_user(void *dst, const void *src, unsigned long len)
{
    record_event(EV_COPY_TO_USER, len, copy_uncopied, 0);
    if (!copy_uncopied)
        harness_copy(dst, src, len);
    return copy_uncopied;
}

int walk_page_range_vma(void *vma, unsigned long start, unsigned long end,
                        const struct mm_walk_ops *ops, void *private)
{
    struct mm_walk walk;

    record_event(EV_WALK, start - LOW_START, end - start, (uint32_t)walk_mode);
    harness_zero(&walk, sizeof(walk));
    walk.ops = ops;
    walk.mm = mm_storage;
    walk.vma = vma;
    walk.action = 0;
    walk.private = private;
    walk_call_count++;

    switch (walk_mode) {
    case WALK_NOOP:
        return 0;
    case WALK_HOLE:
        if (ops->pte_hole)
            return ops->pte_hole(start, end, 0, &walk);
        return 0;
    case WALK_PTE:
        if (ops->pmd_entry)
            return ops->pmd_entry(&fake_pmd, start, end, &walk);
        return 0;
    case WALK_PATTERN: {
        unsigned long pages = (end - start) >> 12;
        for (unsigned long i = 0; i < pages; i++) {
            unsigned long a = start + (i << 12);
            unsigned long e = a + PAGE_SIZE_C;
            int rc;
            if ((walk_pattern >> i) & 1)
                rc = ops->pte_hole ? ops->pte_hole(a, e, 0, &walk) : 0;
            else
                rc = ops->pmd_entry ? ops->pmd_entry(&fake_pmd, a, e, &walk) : 0;
            if (rc)
                return rc;
        }
        return 0;
    }
    case WALK_ERROR:
        return walk_error;
    default:
        return 0;
    }
}

/* ---- comparison infrastructure ---------------------------------------- */

static uint64_t checks;
static uint64_t failures;

static void check_u64(uint64_t oracle, uint64_t rust, const char *what)
{
    checks++;
    if (oracle != rust) {
        if (failures < 100)
            fprintf(stderr, "FAIL %s: oracle=0x%llx rust=0x%llx\n", what,
                    (unsigned long long)oracle, (unsigned long long)rust);
        failures++;
    }
}

static void require_true(bool condition, const char *what)
{
    checks++;
    if (!condition) {
        if (failures < 100)
            fprintf(stderr, "HARNESS/SPEC FAIL %s\n", what);
        failures++;
    }
}

struct result {
    int64_t values[MAX_VALUES];
    uint32_t nvalues;
    struct event events[MAX_EVENTS];
    uint32_t nevents;
    uint32_t overflow;
};

static void putv(struct result *r, int64_t value)
{
    if (r->nvalues >= MAX_VALUES) {
        fprintf(stderr, "result value overflow\n");
        abort();
    }
    r->values[r->nvalues++] = value;
}

static void capture_events(struct result *r)
{
    uint32_t n = event_count < MAX_EVENTS ? event_count : MAX_EVENTS;
    memcpy(r->events, events, n * sizeof(events[0]));
    r->nevents = n;
    r->overflow = event_overflow;
}

static bool event_payload_equal(const struct event *a, const struct event *b)
{
    switch (a->code) {
    case EV_FILEMAP:
        return a->a == b->a && a->b == b->b;
    case EV_PTE_LOCK:
        return a->a == b->a && a->b == b->b;
    case EV_WALK:
    case EV_MTREE:
    case EV_OWNER:
    case EV_PERMISSION:
    case EV_KMALLOC:
    case EV_COPY_TO_USER:
        return a->a == b->a && a->b == b->b && a->c == b->c;
    default:
        return true;
    }
}

static void compare_results(const struct result *o, const struct result *r, const char *name)
{
    check_u64(o->nvalues, r->nvalues, name);
    uint32_t n = o->nvalues < r->nvalues ? o->nvalues : r->nvalues;
    for (uint32_t i = 0; i < n; i++)
        check_u64((uint64_t)o->values[i], (uint64_t)r->values[i], name);

    check_u64(o->nevents, r->nevents, "event count");
    check_u64(o->overflow, r->overflow, "event overflow");
    n = o->nevents < r->nevents ? o->nevents : r->nevents;
    for (uint32_t i = 0; i < n; i++) {
        check_u64(o->events[i].code, r->events[i].code, "event code");
        if (o->events[i].code == r->events[i].code) {
            checks++;
            if (!event_payload_equal(&o->events[i], &r->events[i])) {
                if (failures < 100)
                    fprintf(stderr, "FAIL event payload index %u code %u\n", i, o->events[i].code);
                failures++;
            }
        }
    }
}

static void setup_fake_objects(void)
{
    memset(task_storage, 0, sizeof(task_storage));
    memset(mm_storage, 0, sizeof(mm_storage));
    memset(vma_storage, 0, sizeof(vma_storage));
    memset(file_storage, 0, sizeof(file_storage));
    memset(file2_storage, 0, sizeof(file2_storage));
    memset(mnt_storage, 0, sizeof(mnt_storage));
    memset(mnt2_storage, 0, sizeof(mnt2_storage));
    memset(inode_storage, 0, sizeof(inode_storage));
    memset(inode2_storage, 0, sizeof(inode2_storage));
    memset(idmap_storage, 0, sizeof(idmap_storage));
    memset(idmap2_storage, 0, sizeof(idmap2_storage));
    memset(tmp_storage, 0, sizeof(tmp_storage));
    memset(user_vec, 0, sizeof(user_vec));
    memset(pte_table, 0, sizeof(pte_table));
    memset(folio_storage, 0, sizeof(folio_storage));
    memset(xa_entries, 0, sizeof(xa_entries));
    pte_ptl = 0;
    fake_pmd = 0;

    wr64(task_storage, 0x3c8, (uint64_t)(uintptr_t)mm_storage);
    const_current_task = (uint64_t)(uintptr_t)task_storage;
    __preempt_count = 2;

    /* vm_start, vm_end, vm_pgoff, vm_file, vm_ops at oracle ABI offsets. */
    wr64(vma_storage, 0x00, LOW_START);
    wr64(vma_storage, 0x08, LOW_START + 0x1000000);
    wr64(vma_storage, 0x50, 7);
    wr64(vma_storage, 0x58, (uint64_t)(uintptr_t)file_storage);
    wr64(vma_storage, 0x48, 0);

    /* file inode at +0x20, path.mnt at +0x40, mnt_idmap at mnt+0x18. */
    wr64(file_storage, 0x20, (uint64_t)(uintptr_t)inode_storage);
    wr64(file_storage, 0x40, (uint64_t)(uintptr_t)mnt_storage);
    wr64(mnt_storage, 0x18, (uint64_t)(uintptr_t)idmap_storage);
    wr64(file2_storage, 0x20, (uint64_t)(uintptr_t)inode2_storage);
    wr64(file2_storage, 0x40, (uint64_t)(uintptr_t)mnt2_storage);
    wr64(mnt2_storage, 0x18, (uint64_t)(uintptr_t)idmap2_storage);

    scripted_vma = vma_storage;
    mtree_lookup_enabled = true;
    fail_kmalloc = 0;
    copy_uncopied = 0;
    owner_result = 1;
    permission_result = 0;
    mutate_file_after_owner = false;
    permission_only_new_inode = false;
    pte_lock_fail = false;
    walk_mode = WALK_NOOP;
    walk_error = 0;
    walk_pattern = 0;
    walk_call_count = 0;
}

static void reset_env(void)
{
    setup_fake_objects();
    memset(events, 0, sizeof(events));
    event_count = 0;
    event_overflow = 0;
}

typedef void (*scenario_fn)(const struct implementation *impl, struct result *out);

static const struct implementation oracle_impl = {
    .name = "oracle",
    .softleaf = oracle_softleaf_from_pte,
    .unmapped_impl = oracle___mincore_unmapped_range,
    .unmapped_cb = oracle_mincore_unmapped_range,
    .pte_range = oracle_mincore_pte_range,
    .pud_entry = oracle_mincore_pud_entry,
    .hugetlb = oracle_mincore_hugetlb,
    .sys = oracle___x64_sys_mincore,
};

static const struct implementation rust_impl = {
    .name = "rust",
    .softleaf = softleaf_from_pte,
    .unmapped_impl = __mincore_unmapped_range,
    .unmapped_cb = mincore_unmapped_range,
    .pte_range = mincore_pte_range,
    .pud_entry = mincore_pud_entry,
    .hugetlb = mincore_hugetlb,
    .sys = __x64_sys_mincore,
};

static void run_scenario(const char *name, scenario_fn fn)
{
    struct result *oracle = calloc(1, sizeof(*oracle));
    struct result *rust = calloc(1, sizeof(*rust));
    require_true(oracle != NULL && rust != NULL, "scenario result allocation");

    reset_env();
    fn(&oracle_impl, oracle);
    capture_events(oracle);

    reset_env();
    fn(&rust_impl, rust);
    capture_events(rust);

    compare_results(oracle, rust, name);
    free(oracle);
    free(rust);
}

/* ---- softleaf architecture-independent representation ------------------ */

static uint64_t softleaf_model(uint64_t pte)
{
    if ((pte & 0x101) != 0 || (pte & ~0x60ULL) == 0)
        return 0;
    uint64_t cleared = pte & ~0x8ULL;
    uint64_t arch_type = cleared >> 59;
    uint64_t arch_offset = (~cleared << 5) >> 14;
    return (arch_type << 58) | (arch_offset & ((1ULL << 58) - 1));
}

static void sc_softleaf(const struct implementation *impl, struct result *out)
{
    static const uint64_t fixed[] = {
        0, 1, 0x100, 0x101, 0x20, 0x40, 0x60, 0x61,
        0x4, 0x8, 0x400, 0x602, 0xfff, 0xfffffffffffff000ULL,
    };
    uint32_t total = 0;

    for (uint32_t i = 0; i < sizeof(fixed) / sizeof(fixed[0]); i++) {
        uint64_t got = impl->softleaf(fixed[i]);
        putv(out, (int64_t)got);
        require_true(got == softleaf_model(fixed[i]), "fixed softleaf model");
        total++;
    }

    for (uint32_t type = 0; type < 32; type++) {
        static const uint64_t lowbits[] = { 0x400, 0x408, 0x123456780, 0x20 };
        for (uint32_t j = 0; j < 4; j++) {
            uint64_t pte = ((uint64_t)type << 59) | lowbits[j];
            uint64_t got = impl->softleaf(pte);
            putv(out, (int64_t)got);
            require_true(got == softleaf_model(pte), "typed softleaf model");
            total++;
        }
    }

    uint64_t x = 0x123456789abcdef1ULL;
    for (uint32_t i = 0; i < 512; i++) {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        uint64_t got = impl->softleaf(x);
        putv(out, (int64_t)got);
        require_true(got == softleaf_model(x), "random softleaf model");
        total++;
    }
    require_true(total == 14 + 128 + 512, "softleaf matrix count");
}

/* ---- unmapped/cache lookup callbacks ------------------------------------ */

static void setup_folio(unsigned int n, uint64_t flags, uint32_t refcount)
{
    memset(folio_storage[n], 0, sizeof(folio_storage[n]));
    wr64(folio_storage[n], 0, flags);
    wr32(folio_storage[n], 0x34, refcount);
}

static void encode_bytes(struct result *out, const unsigned char *vec, uint32_t nr)
{
    for (uint32_t i = 0; i < nr; i++)
        putv(out, vec[i]);
}

static void sc_unmapped(const struct implementation *impl, struct result *out)
{
    unsigned char vec[32];
    unsigned long base = LOW_START;

    /* Anonymous range: all absent, exact page count return. */
    wr64(vma_storage, 0x58, 0);
    memset(vec, 0xaa, sizeof(vec));
    int rc = impl->unmapped_impl(base, base + 4 * PAGE_SIZE_C, vma_storage, vec);
    putv(out, rc);
    encode_bytes(out, vec, 8);
    require_true(rc == 4, "anonymous unmapped return");
    require_true(vec[0] == 0 && vec[1] == 0 && vec[2] == 0 && vec[3] == 0 && vec[4] == 0xaa,
                 "anonymous unmapped bytes");

    /* File cache matrix: NULL, uptodate folio/refcount one, non-uptodate
     * folio/refcount two, and an xarray value.  linear_page_index uses
     * vm_pgoff=7 and addr-vm_start=3 pages, so the first index is 10.
     */
    wr64(vma_storage, 0x58, (uint64_t)(uintptr_t)file_storage);
    setup_folio(0, 1ULL << 3, 1);
    setup_folio(1, 0, 2);
    xa_entries[10] = NULL;
    xa_entries[11] = folio_storage[0];
    xa_entries[12] = folio_storage[1];
    xa_entries[13] = (void *)3;
    memset(vec, 0xaa, sizeof(vec));
    rc = impl->unmapped_impl(base + 3 * PAGE_SIZE_C, base + 7 * PAGE_SIZE_C,
                             vma_storage, vec);
    putv(out, rc);
    encode_bytes(out, vec, 8);
    putv(out, (int32_t)rd64(folio_storage[0], 0x34));
    putv(out, (int32_t)rd64(folio_storage[1], 0x34));
    require_true(rc == 4, "file unmapped return");
    require_true(vec[0] == 0 && vec[1] == 1 && vec[2] == 0 && vec[3] == 0,
                 "file cache residency bytes");
    require_true((uint32_t)rd64(folio_storage[0], 0x34) == 0,
                 "uptodate folio ref dropped to zero");
    require_true((uint32_t)rd64(folio_storage[1], 0x34) == 1,
                 "nonuptodate folio ref decremented");

    /* Zero-length range performs no lookup and writes nothing. */
    memset(vec, 0xaa, sizeof(vec));
    memset(xa_entries, 0, sizeof(xa_entries));
    rc = impl->unmapped_impl(base, base, vma_storage, vec);
    putv(out, rc);
    putv(out, vec[0]);
    require_true(rc == 0 && vec[0] == 0xaa, "zero unmapped range");

    /* pte_hole callback advances walk.private by the sign-extended int return. */
    wr64(vma_storage, 0x58, 0);
    memset(vec, 0xaa, sizeof(vec));
    struct mm_walk walk;
    memset(&walk, 0, sizeof(walk));
    walk.vma = vma_storage;
    walk.private = vec;
    rc = impl->unmapped_cb(base, base + 3 * PAGE_SIZE_C, 0, &walk);
    putv(out, rc);
    putv(out, walk.private - vec);
    encode_bytes(out, vec, 4);
    require_true(rc == 0 && walk.private == vec + 3, "unmapped callback advancement");

    /* PUD callback only observes the entry in this configuration. */
    uint64_t pud = 0xdeadbeef;
    rc = impl->pud_entry(&pud, base, base + PAGE_SIZE_C, &walk);
    putv(out, rc);
    putv(out, (int64_t)pud);
    require_true(rc == 0 && pud == 0xdeadbeef, "pud callback observe-only");

    /* The huge callback must terminate through UD2 in both implementations. */
    pid_t pid = fork();
    if (pid == 0) {
        impl->hugetlb(NULL, 0, 0, 0, &walk);
        _exit(0);
    }
    int status = 0;
    if (pid > 0)
        waitpid(pid, &status, 0);
    putv(out, status);
    require_true(pid > 0 && WIFSIGNALED(status) && WTERMSIG(status) == SIGILL,
                 "hugetlb callback UD2 signal");
}

/* ---- PTE-range scanning -------------------------------------------------- */

static void sc_pte_range(const struct implementation *impl, struct result *out)
{
    unsigned char vec[16];
    unsigned long base = LOW_START;

    /* Ten entries cover none, PTE marker, present, protnone, three swap types,
     * exclusive-swap-bit clearing, and both KNL-erratum-masked none forms.
     */
    pte_table[0] = 0;
    pte_table[1] = (31ULL << 59) | 0x400;
    pte_table[2] = 0x001;
    pte_table[3] = 0x100;
    pte_table[4] = 0x400;
    pte_table[5] = (1ULL << 59) | 0x400;
    pte_table[6] = (2ULL << 59) | 0x408;
    pte_table[7] = (30ULL << 59) | 0x400;
    pte_table[8] = 0x20;
    pte_table[9] = 0x60;

    setup_folio(0, 1ULL << 3, 1);
    setup_folio(1, 0, 1);
    xa_entries[7] = folio_storage[0];  /* page0 cache index: vm_pgoff 7 */
    xa_entries[8] = NULL;              /* page1 marker lookup */
    xa_entries[15] = folio_storage[1]; /* page8 erratum-none lookup */
    xa_entries[16] = NULL;             /* page9 erratum-none lookup */

    memset(vec, 0xaa, sizeof(vec));
    struct mm_walk walk;
    memset(&walk, 0, sizeof(walk));
    walk.mm = mm_storage;
    walk.vma = vma_storage;
    walk.private = vec;
    walk.action = 0;
    __preempt_count = 2;

    int rc = impl->pte_range(&fake_pmd, base, base + 10 * PAGE_SIZE_C, &walk);
    putv(out, rc);
    putv(out, walk.action);
    putv(out, walk.private - vec);
    putv(out, (int64_t)__preempt_count);
    encode_bytes(out, vec, 12);
    putv(out, pte_ptl);

    static const unsigned char expect[10] = { 1, 0, 1, 1, 0, 0, 0, 0, 0, 0 };
    require_true(rc == 0 && walk.action == 0 && walk.private == vec + 10,
                 "pte range progress");
    require_true(memcmp(vec, expect, 10) == 0, "pte range residency vector");
    require_true(__preempt_count == 1, "pte range preempt decrement");
    require_true(pte_ptl == 0, "pte lock released");

    /* pte_offset_map_lock failure stores ACTION_AGAIN and does not unlock or
     * decrement preemption/private state.
     */
    pte_lock_fail = true;
    memset(&walk, 0, sizeof(walk));
    walk.mm = mm_storage;
    walk.vma = vma_storage;
    walk.private = vec + 5;
    walk.action = 0;
    __preempt_count = 2;
    rc = impl->pte_range(&fake_pmd, base, base + PAGE_SIZE_C, &walk);
    putv(out, rc);
    putv(out, walk.action);
    putv(out, walk.private - vec);
    putv(out, (int64_t)__preempt_count);
    require_true(rc == 0 && walk.action == 2 && walk.private == vec + 5 &&
                 __preempt_count == 2, "pte lock failure action");
    pte_lock_fail = false;

    /* Force the zero preempt-count edge so the direct thunk call is visible. */
    pte_table[0] = 1;
    memset(&walk, 0, sizeof(walk));
    walk.mm = mm_storage;
    walk.vma = vma_storage;
    walk.private = vec;
    __preempt_count = 1;
    rc = impl->pte_range(&fake_pmd, base, base + PAGE_SIZE_C, &walk);
    putv(out, rc);
    putv(out, (int64_t)__preempt_count);
    require_true(rc == 0 && __preempt_count == 0, "preempt thunk edge");
}

/* ---- syscall validation and integration ---------------------------------- */

static void write_regs(void *regs, uint64_t start, uint64_t len, uint64_t vec)
{
    memset(regs, 0, 0x100);
    wr64(regs, 0x70, start);
    wr64(regs, 0x68, len);
    wr64(regs, 0x60, vec);
}

static void sc_sys_validate(const struct implementation *impl, struct result *out)
{
    unsigned char regs[0x100] __attribute__((aligned(64)));
    long rc;

    write_regs(regs, LOW_START + 1, PAGE_SIZE_C, (uint64_t)(uintptr_t)user_vec);
    rc = impl->sys(regs);
    putv(out, rc);
    require_true(rc == -22, "unaligned mincore EINVAL");

    write_regs(regs, USER_PTR_LIMIT - PAGE_SIZE_C, 2 * PAGE_SIZE_C,
               (uint64_t)(uintptr_t)user_vec);
    rc = impl->sys(regs);
    putv(out, rc);
    require_true(rc == -12, "bad source range ENOMEM");

    write_regs(regs, LOW_START, PAGE_SIZE_C, USER_PTR_LIMIT);
    rc = impl->sys(regs);
    putv(out, rc);
    require_true(rc == -14, "bad vec range EFAULT");

    fail_kmalloc = 1;
    write_regs(regs, LOW_START, PAGE_SIZE_C, (uint64_t)(uintptr_t)user_vec);
    rc = impl->sys(regs);
    putv(out, rc);
    require_true(rc == -11, "kmalloc failure EAGAIN");
    fail_kmalloc = 0;

    /* len=0 still allocates/frees the temporary page and returns success. */
    write_regs(regs, LOW_START, 0, (uint64_t)(uintptr_t)user_vec);
    rc = impl->sys(regs);
    putv(out, rc);
    require_true(rc == 0, "zero length success");
}

static void setup_pte_for_sys(void)
{
    memset(pte_table, 0, sizeof(pte_table));
    pte_table[0] = 1;
    pte_table[1] = 0;
    pte_table[2] = 0x100;
    pte_table[3] = 0x400;
    setup_folio(0, 1ULL << 3, 1);
    xa_entries[8] = folio_storage[0]; /* page1 hole/present lookup in this VMA */
}

static void sc_sys_integrate(const struct implementation *impl, struct result *out)
{
    unsigned char regs[0x100] __attribute__((aligned(64)));
    long rc;

    /* Anonymous four-page hole: vm_ops==NULL permits the walk even without a
     * file; all bytes are absent and syscall success resets retval to zero.
     */
    wr64(vma_storage, 0x00, LOW_START);
    wr64(vma_storage, 0x08, LOW_START + 0x2000000);
    wr64(vma_storage, 0x48, 0);
    wr64(vma_storage, 0x58, 0);
    walk_mode = WALK_HOLE;
    memset(user_vec, 0xaa, 16);
    write_regs(regs, LOW_START, 3 * PAGE_SIZE_C + 100, (uint64_t)(uintptr_t)user_vec);
    rc = impl->sys(regs);
    putv(out, rc);
    encode_bytes(out, user_vec, 6);
    putv(out, (int64_t)walk_call_count);
    require_true(rc == 0 && user_vec[0] == 0 && user_vec[1] == 0 &&
                 user_vec[2] == 0 && user_vec[3] == 0 && user_vec[4] == 0xaa,
                 "anonymous syscall hole result");
    require_true(walk_call_count == 1, "anonymous one walker call");

    /* File-backed PTE scan through the complete syscall/copy path. */
    wr64(vma_storage, 0x58, (uint64_t)(uintptr_t)file_storage);
    wr64(vma_storage, 0x48, 0);
    wr64(vma_storage, 0x50, 7);
    walk_mode = WALK_PTE;
    setup_pte_for_sys();
    memset(user_vec, 0xaa, 16);
    write_regs(regs, LOW_START, 4 * PAGE_SIZE_C, (uint64_t)(uintptr_t)user_vec);
    rc = impl->sys(regs);
    putv(out, rc);
    encode_bytes(out, user_vec, 6);
    require_true(rc == 0 && user_vec[0] == 1 && user_vec[1] == 1 &&
                 user_vec[2] == 1 && user_vec[3] == 0,
                 "file PTE syscall vector");

    /* Side-channel suppression: non-anonymous vma without a file supplies all
     * ones without invoking the pagewalker.
     */
    wr64(vma_storage, 0x48, 1);
    wr64(vma_storage, 0x58, 0);
    walk_mode = WALK_ERROR;
    walk_error = -99;
    memset(user_vec, 0xaa, 16);
    write_regs(regs, LOW_START, 2 * PAGE_SIZE_C, (uint64_t)(uintptr_t)user_vec);
    rc = impl->sys(regs);
    putv(out, rc);
    encode_bytes(out, user_vec, 4);
    putv(out, (int64_t)walk_call_count);
    require_true(rc == 0 && user_vec[0] == 1 && user_vec[1] == 1,
                 "permission suppression ones");

    /* Owner/permission extern-boundary reload: the owner callback mutates the
     * file inode/mnt.  Permission succeeds only with the reloaded new inode
     * and new idmap, matching upstream's separate second expression.
     */
    wr64(vma_storage, 0x48, 1);
    wr64(vma_storage, 0x58, (uint64_t)(uintptr_t)file_storage);
    owner_result = 0;
    permission_only_new_inode = true;
    mutate_file_after_owner = true;
    walk_mode = WALK_HOLE;
    memset(user_vec, 0xaa, 8);
    write_regs(regs, LOW_START, PAGE_SIZE_C, (uint64_t)(uintptr_t)user_vec);
    rc = impl->sys(regs);
    putv(out, rc);
    putv(out, user_vec[0]);
    require_true(rc == 0 && user_vec[0] == 0,
                 "permission extern reload permits walk");
    mutate_file_after_owner = false;
    permission_only_new_inode = false;
    owner_result = 1;

    /* Walker errors are sign-extended and propagated exactly. */
    wr64(vma_storage, 0x48, 0);
    walk_mode = WALK_ERROR;
    walk_error = -22;
    write_regs(regs, LOW_START, PAGE_SIZE_C, (uint64_t)(uintptr_t)user_vec);
    rc = impl->sys(regs);
    putv(out, rc);
    require_true(rc == -22, "walker error propagation");

    /* Missing VMA is -ENOMEM after the mmap lock round trip. */
    mtree_lookup_enabled = false;
    write_regs(regs, LOW_START, PAGE_SIZE_C, (uint64_t)(uintptr_t)user_vec);
    rc = impl->sys(regs);
    putv(out, rc);
    require_true(rc == -12, "missing vma ENOMEM");
    mtree_lookup_enabled = true;

    /* Copy failure is converted to -EFAULT and still frees tmp. */
    walk_mode = WALK_HOLE;
    copy_uncopied = 1;
    write_regs(regs, LOW_START, PAGE_SIZE_C, (uint64_t)(uintptr_t)user_vec);
    rc = impl->sys(regs);
    putv(out, rc);
    require_true(rc == -14, "copy failure EFAULT");
    copy_uncopied = 0;

    /* Multi-chunk scan: 4097 entries produce exactly two walker/copy rounds. */
    wr64(vma_storage, 0x48, 0);
    wr64(vma_storage, 0x58, 0);
    wr64(vma_storage, 0x08, LOW_START + 0x20000000);
    walk_mode = WALK_HOLE;
    walk_call_count = 0;
    memset(user_vec, 0xaa, sizeof(user_vec));
    write_regs(regs, LOW_START, 4097ULL * PAGE_SIZE_C,
               (uint64_t)(uintptr_t)user_vec);
    rc = impl->sys(regs);
    putv(out, rc);
    putv(out, (int64_t)walk_call_count);
    putv(out, user_vec[0]);
    putv(out, user_vec[4095]);
    putv(out, user_vec[4096]);
    require_true(rc == 0 && walk_call_count == 2 &&
                 user_vec[0] == 0 && user_vec[4095] == 0 && user_vec[4096] == 0,
                 "multi-chunk syscall scan");
}

int main(void)
{
    /* kmalloc index 12 target exists; the object uses only the table memory. */
    for (uint32_t i = 0; i < 2; i++)
        for (uint32_t j = 0; j < 16; j++)
            kmalloc_caches[i][j] = (void *)(uintptr_t)(0x1000 + j);

    run_scenario("softleaf-matrix", sc_softleaf);
    run_scenario("unmapped-cache-callbacks", sc_unmapped);
    run_scenario("pte-range-state-machine", sc_pte_range);
    run_scenario("syscall-validation", sc_sys_validate);
    run_scenario("syscall-integration", sc_sys_integrate);

    if (failures) {
        fprintf(stderr, "mincore differential FAIL: checks=%llu failures=%llu\n",
                (unsigned long long)checks, (unsigned long long)failures);
        return 1;
    }
    fprintf(stderr, "mincore differential PASS: checks=%llu failures=0\n",
            (unsigned long long)checks);
    return 0;
}
