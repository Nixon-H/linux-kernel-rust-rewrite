// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential harness for mm/pagewalk.  It executes the exact
 * machine code in the renamed GCC oracle object and in the genuine Rust
 * object against a harness-controlled VMA/mm/page-table/callback/locking
 * environment.  Validation-only tooling; neither the harness nor the renamed
 * object copies participates in the kernel build.
 */
#define _GNU_SOURCE
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define PAGE_SIZE_C 4096UL
#define MAX_EVENTS 200000
#define MAX_VALUES 300000
#define MAX_VMAS 8
#define EINVAL_C 22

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
    int (*pgd_entry)(void *, unsigned long, unsigned long, struct mm_walk *);
    int (*p4d_entry)(void *, unsigned long, unsigned long, struct mm_walk *);
    int (*pud_entry)(void *, unsigned long, unsigned long, struct mm_walk *);
    int (*pmd_entry)(void *, unsigned long, unsigned long, struct mm_walk *);
    int (*pte_entry)(void *, unsigned long, unsigned long, struct mm_walk *);
    int (*pte_hole)(unsigned long, unsigned long, int, struct mm_walk *);
    void *hugetlb_entry;
    int (*test_walk)(unsigned long, unsigned long, struct mm_walk *);
    int (*pre_vma)(unsigned long, unsigned long, struct mm_walk *);
    void (*post_vma)(struct mm_walk *);
    int (*install_pte)(unsigned long, unsigned long, void *, struct mm_walk *);
    int walk_lock;
};

_Static_assert(sizeof(struct mm_walk) == 0x30, "mm_walk size");
_Static_assert(sizeof(struct mm_walk_ops) == 0x60, "mm_walk_ops size");

struct implementation {
    const char *name;
    int (*walk_page_test)(unsigned long, unsigned long, struct mm_walk *);
    void (*process_vma)(void *, int);
    int (*pgd_none_or_clear_bad)(void *);
    int (*test_ti)(void *);
    void *(*p4d_offset)(void *, unsigned long);
    int (*walk_pte_inner)(void *, unsigned long, unsigned long, struct mm_walk *);
    int (*walk_pgd)(unsigned long, unsigned long, struct mm_walk *);
    int (*walk_impl)(unsigned long, unsigned long, struct mm_walk *);
    int (*walk_mm_unsafe)(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *);
    int (*walk_page_range)(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *);
    int (*walk_kernel_lockless)(unsigned long, unsigned long, const struct mm_walk_ops *, void *, void *);
    int (*walk_kernel)(unsigned long, unsigned long, const struct mm_walk_ops *, void *, void *);
    int (*walk_debug)(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *, void *);
    int (*walk_vma_unsafe)(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *);
    int (*walk_vma_range)(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *);
    int (*walk_vma)(void *, const struct mm_walk_ops *, void *);
    int (*walk_mapping)(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *);
    void *(*folio_start)(void *, void *, unsigned long, int);
};

extern int oracle_walk_page_test(unsigned long, unsigned long, struct mm_walk *);
extern void oracle_process_vma_walk_lock(void *, int);
extern int oracle_pgd_none_or_clear_bad(void *);
extern void *oracle_p4d_offset(void *, unsigned long);
extern int oracle_walk_pte_range_inner(void *, unsigned long, unsigned long, struct mm_walk *);
extern int oracle_walk_pgd_range(unsigned long, unsigned long, struct mm_walk *);
extern int oracle___walk_page_range(unsigned long, unsigned long, struct mm_walk *);
extern int oracle_walk_page_range_mm_unsafe(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *);
extern int oracle_walk_page_range(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *);
extern int oracle_walk_kernel_page_table_range_lockless(unsigned long, unsigned long, const struct mm_walk_ops *, void *, void *);
extern int oracle_walk_kernel_page_table_range(unsigned long, unsigned long, const struct mm_walk_ops *, void *, void *);
extern int oracle_walk_page_range_debug(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *, void *);
extern int oracle_walk_page_range_vma_unsafe(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *);
extern int oracle_walk_page_range_vma(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *);
extern int oracle_walk_page_vma(void *, const struct mm_walk_ops *, void *);
extern int oracle_walk_page_mapping(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *);
extern void *oracle_folio_walk_start(void *, void *, unsigned long, int);

extern int walk_page_test(unsigned long, unsigned long, struct mm_walk *);
extern void process_vma_walk_lock(void *, int);
extern int pgd_none_or_clear_bad(void *);
extern void *p4d_offset(void *, unsigned long);
extern int walk_pte_range_inner(void *, unsigned long, unsigned long, struct mm_walk *);
extern int walk_pgd_range(unsigned long, unsigned long, struct mm_walk *);
extern int __walk_page_range(unsigned long, unsigned long, struct mm_walk *);
extern int walk_page_range_mm_unsafe(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *);
extern int walk_page_range(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *);
extern int walk_kernel_page_table_range_lockless(unsigned long, unsigned long, const struct mm_walk_ops *, void *, void *);
extern int walk_kernel_page_table_range(unsigned long, unsigned long, const struct mm_walk_ops *, void *, void *);
extern int walk_page_range_debug(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *, void *);
extern int walk_page_range_vma_unsafe(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *);
extern int walk_page_range_vma(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *);
extern int walk_page_vma(void *, const struct mm_walk_ops *, void *);
extern int walk_page_mapping(void *, unsigned long, unsigned long, const struct mm_walk_ops *, void *);
extern void *folio_walk_start(void *, void *, unsigned long, int);

/* asm labels are required for the dot in the oracle-local constant-propagation
 * symbol name. */
extern int oracle_test_ti_constprop_alias(void *) __asm__("oracle_test_ti_thread_flag.constprop.0");
extern int test_ti_constprop_alias(void *) __asm__("test_ti_thread_flag.constprop.0");

/* ---- small byte-wise helpers: kernel objects do not preserve user libc's
 * stack/vector assumptions when calling back into validation externs. */
static void hz(void *p, size_t n)
{
    volatile unsigned char *c = p;
    for (size_t i = 0; i < n; i++)
        c[i] = 0;
}

static void wr64(void *base, size_t off, uint64_t v)
{
    volatile unsigned char *p = (unsigned char *)base + off;
    for (unsigned int i = 0; i < 8; i++)
        p[i] = (unsigned char)(v >> (i * 8));
}

static void wr32(void *base, size_t off, uint32_t v)
{
    volatile unsigned char *p = (unsigned char *)base + off;
    for (unsigned int i = 0; i < 4; i++)
        p[i] = (unsigned char)(v >> (i * 8));
}

static uint64_t rd64(const void *base, size_t off)
{
    const volatile unsigned char *p = (const unsigned char *)base + off;
    uint64_t v = 0;
    for (unsigned int i = 0; i < 8; i++)
        v |= (uint64_t)p[i] << (i * 8);
    return v;
}

static uint32_t rd32(const void *base, size_t off)
{
    const volatile unsigned char *p = (const unsigned char *)base + off;
    uint32_t v = 0;
    for (unsigned int i = 0; i < 4; i++)
        v |= (uint32_t)p[i] << (i * 8);
    return v;
}

/* ---- harness-controlled kernel environment ---------------------------- */

unsigned char boot_cpu_data[512] __attribute__((aligned(8)));
uint64_t const_current_task;
uint64_t __preempt_count;
unsigned char init_mm[256] __attribute__((aligned(8)));
uint32_t pgdir_shift;
uint32_t ptrs_per_p4d;
uint64_t page_offset_base;
uint64_t vmemmap_base;
uint64_t zero_page_pfn;

enum event_code {
    EV_PGD_CLEAR = 1,
    EV_P4D_CLEAR = 2,
    EV_ALLOC_P4D = 3,
    EV_ALLOC_PUD = 4,
    EV_ALLOC_PMD = 5,
    EV_ALLOC_PTE = 6,
    EV_MAP = 7,
    EV_MAP_LOCK = 8,
    EV_RAW_UNLOCK = 9,
    EV_PREEMPT_THUNK = 10,
    EV_VMA_BEGIN = 11,
    EV_VMA_END = 12,
    EV_VMA_STARTWRITE = 13,
    EV_NORMAL_PAGE = 14,
    EV_FIND_VMA = 15,
    EV_ITER_FIRST = 16,
    EV_ITER_NEXT = 17,
    CB_PGD = 32,
    CB_P4D = 33,
    CB_PUD = 34,
    CB_PMD = 35,
    CB_PTE = 36,
    CB_HOLE = 37,
    CB_TEST = 38,
    CB_PRE = 39,
    CB_POST = 40,
    CB_INSTALL = 41,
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
        event_overflow++;
    }
}

struct result {
    int64_t values[MAX_VALUES];
    uint32_t nr_values;
    uint32_t overflow;
};

static uint64_t checks;
static uint64_t failures;

static void putv(struct result *out, int64_t v)
{
    uint32_t n = out->nr_values;
    if (n < MAX_VALUES)
        out->values[out->nr_values++] = v;
    else
        out->overflow++;
}

static void require_true(bool ok, const char *what)
{
    checks++;
    if (!ok) {
        failures++;
        fprintf(stderr, "MODEL FAIL: %s\n", what);
    }
}

static void capture_events(struct result *out)
{
    putv(out, (int64_t)event_count);
    putv(out, (int64_t)event_overflow);
    uint32_t n = event_count < MAX_EVENTS ? event_count : MAX_EVENTS;
    for (uint32_t i = 0; i < n; i++) {
        putv(out, events[i].code);
        putv(out, (int64_t)events[i].a);
        putv(out, (int64_t)events[i].b);
        putv(out, (int64_t)events[i].c);
    }
    putv(out, (int64_t)__preempt_count);
}

static void compare_results(const struct result *a, const struct result *b, const char *name)
{
    checks++;
    uint32_t n = a->nr_values < b->nr_values ? a->nr_values : b->nr_values;
    bool same = a->nr_values == b->nr_values && a->overflow == b->overflow;
    for (uint32_t i = 0; i < n && same; i++) {
        checks++;
        if (a->values[i] != b->values[i]) {
            same = false;
            fprintf(stderr, "first mismatch at %u: oracle=%lld rust=%lld\n",
                    i, (long long)a->values[i], (long long)b->values[i]);
            for (uint32_t j = i > 24 ? i - 24 : 0; j < i + 12 && j < a->nr_values && j < b->nr_values; j++)
                fprintf(stderr, "  [%u] o=%lld r=%lld\n", j,
                        (long long)a->values[j], (long long)b->values[j]);
        }
    }
    if (!same) {
        failures++;
        fprintf(stderr, "DIFF FAIL: %s counts %u/%u\n", name, a->nr_values, b->nr_values);
    }
}

/* Fake object storage. */
static unsigned char task_storage[2048] __attribute__((aligned(8)));
static unsigned char mm_storage[256] __attribute__((aligned(8)));
static unsigned char vma_storage[MAX_VMAS][256] __attribute__((aligned(8)));
static unsigned char mapping_storage[128] __attribute__((aligned(8)));
static unsigned char fw_storage[0x40] __attribute__((aligned(8)));
static unsigned char normal_page_storage[128] __attribute__((aligned(64)));
static unsigned char head_page_storage[128] __attribute__((aligned(64)));
static unsigned char zero_page_storage[128] __attribute__((aligned(64)));
static uint64_t inner_ptes[16] __attribute__((aligned(4096)));

/* Sixteen aligned 512-entry table pages form the synthetic four/five-level
 * page-table pool.  With no-pie userspace these addresses fit the x86 PFN
 * field, and page_offset_base is zero in the controlled environment. */
static uint64_t table_pool[20][512] __attribute__((aligned(4096)));
static uint32_t table_pool_used;

#define PTE_PFN_MASK_C 0x000ffffffffff000ULL
#define TABLE_FLAGS_C 0x63ULL
#define USER_PTE_FLAGS_C 0x67ULL

static uint64_t table_entry(void *table)
{
    return ((uint64_t)(uintptr_t)table & PTE_PFN_MASK_C) | TABLE_FLAGS_C;
}

static uint64_t *new_table(void)
{
    require_true(table_pool_used < 20, "table pool capacity");
    return table_pool[table_pool_used++];
}

static void clear_tables(void)
{
    hz(table_pool, sizeof(table_pool));
    table_pool_used = 0;
}

static void set_la57(bool enabled)
{
    if (enabled)
        boot_cpu_data[0x72] |= 1;
    else
        boot_cpu_data[0x72] &= (unsigned char)~1;
    pgdir_shift = enabled ? 48 : 39;
    ptrs_per_p4d = enabled ? 512 : 1;
}

static unsigned int pgd_index_c(unsigned long addr)
{
    return (unsigned int)((addr >> pgdir_shift) & 511);
}

static uint64_t *wire_page(unsigned long addr)
{
    uint64_t *pgd = table_pool[0];
    uint64_t *p4d;
    uint64_t *pud;
    uint64_t *pmd;

    if (table_pool_used == 0)
        table_pool_used = 1;

    unsigned int igd = pgd_index_c(addr);
    unsigned int i4 = (unsigned int)((addr >> 39) & (ptrs_per_p4d - 1));
    unsigned int iu = (unsigned int)((addr >> 30) & 511);
    unsigned int im = (unsigned int)((addr >> 21) & 511);
    unsigned int it = (unsigned int)((addr >> 12) & 511);

    if (!pgd[igd]) {
        uint64_t *t = new_table();
        pgd[igd] = table_entry(t);
    }
    if (ptrs_per_p4d == 1) {
        p4d = pgd;
        i4 = 0;
        /* In the folded composition the PGD entry already points at the PUD
         * table; do not interpret the PGD page as a p4d table page. */
        pud = (uint64_t *)(uintptr_t)(pgd[igd] & PTE_PFN_MASK_C);
    } else {
        p4d = (uint64_t *)(uintptr_t)(pgd[igd] & PTE_PFN_MASK_C);
        if (!p4d[i4]) {
            uint64_t *t = new_table();
            p4d[i4] = table_entry(t);
        }
        pud = (uint64_t *)(uintptr_t)(p4d[i4] & PTE_PFN_MASK_C);
    }

    if (!pud[iu]) {
        uint64_t *t = new_table();
        pud[iu] = table_entry(t);
    }
    pmd = (uint64_t *)(uintptr_t)(pud[iu] & PTE_PFN_MASK_C);
    if (!pmd[im]) {
        uint64_t *t = new_table();
        pmd[im] = table_entry(t);
    }
    return &((uint64_t *)(uintptr_t)(pmd[im] & PTE_PFN_MASK_C))[it];
}

static void wire_range(unsigned long start, unsigned long end, uint64_t pte_flags)
{
    for (unsigned long a = start; a < end; a += PAGE_SIZE_C) {
        uint64_t *pte = wire_page(a);
        if (!*pte)
            *pte = (((uint64_t)(a >> 12) + 0x100) << 12) | pte_flags;
    }
}

static uint64_t *entry_ptr_for(unsigned long addr, unsigned int level)
{
    unsigned int igd = pgd_index_c(addr);
    unsigned int i4 = (unsigned int)((addr >> 39) & (ptrs_per_p4d - 1));
    unsigned int iu = (unsigned int)((addr >> 30) & 511);
    unsigned int im = (unsigned int)((addr >> 21) & 511);
    unsigned int it = (unsigned int)((addr >> 12) & 511);
    uint64_t *pgd = table_pool[0];
    if (level == 0)
        return &pgd[igd];
    if (ptrs_per_p4d == 1) {
        if (level == 1)
            return &pgd[igd];
    } else {
        uint64_t *p4d = (uint64_t *)(uintptr_t)(pgd[igd] & PTE_PFN_MASK_C);
        if (level == 1)
            return &p4d[i4];
        uint64_t *pud0 = (uint64_t *)(uintptr_t)(p4d[i4] & PTE_PFN_MASK_C);
        if (level == 2)
            return &pud0[iu];
        uint64_t *pmd0 = (uint64_t *)(uintptr_t)(pud0[iu] & PTE_PFN_MASK_C);
        if (level == 3)
            return &pmd0[im];
        uint64_t *pt0 = (uint64_t *)(uintptr_t)(pmd0[im] & PTE_PFN_MASK_C);
        return &pt0[it];
    }
    uint64_t *pud = (uint64_t *)(uintptr_t)(pgd[igd] & PTE_PFN_MASK_C);
    if (level == 2)
        return &pud[iu];
    uint64_t *pmd = (uint64_t *)(uintptr_t)(pud[iu] & PTE_PFN_MASK_C);
    if (level == 3)
        return &pmd[im];
    uint64_t *pt = (uint64_t *)(uintptr_t)(pmd[im] & PTE_PFN_MASK_C);
    return &pt[it];
}

/* ---- callback scripting ------------------------------------------------ */

enum cb_kind {
    K_PGD = 0,
    K_P4D = 1,
    K_PUD = 2,
    K_PMD = 3,
    K_PTE = 4,
    K_HOLE = 5,
    K_TEST = 6,
    K_PRE = 7,
    K_INSTALL = 8,
    K_KINDS = 9,
};

static uint32_t cb_calls[K_KINDS];
static int cb_error_at[K_KINDS];
static int cb_error_value[K_KINDS];
static int cb_action_mode[K_KINDS];
static uint32_t cb_again_limit[K_KINDS];
static int test_script[32];
static uint32_t test_script_len;
static int pre_script[16];
static uint32_t pre_script_len;
static int install_script[16];
static uint32_t install_script_len;
static int pte_mutate_mm_mode;

static void clear_callback_script(void)
{
    hz(cb_calls, sizeof(cb_calls));
    for (int i = 0; i < K_KINDS; i++) {
        cb_error_at[i] = -1;
        cb_error_value[i] = 0;
        cb_action_mode[i] = 0;
        cb_again_limit[i] = 0;
    }
    hz(test_script, sizeof(test_script));
    test_script_len = 0;
    hz(pre_script, sizeof(pre_script));
    pre_script_len = 0;
    hz(install_script, sizeof(install_script));
    install_script_len = 0;
    pte_mutate_mm_mode = 0;
}

static int scripted_result(int kind, int *script, uint32_t len)
{
    uint32_t n = cb_calls[kind];
    if (n < len)
        return script[n];
    return 0;
}

static int finish_callback(int kind, struct mm_walk *walk)
{
    uint32_t n = cb_calls[kind]++;
    if (kind == K_TEST) {
        int rc = scripted_result(kind, test_script, test_script_len);
        return rc;
    }
    if (kind == K_PRE)
        return scripted_result(kind, pre_script, pre_script_len);
    if (kind == K_INSTALL)
        return scripted_result(kind, install_script, install_script_len);
    if (cb_error_at[kind] >= 0 && (uint32_t)cb_error_at[kind] == n)
        return cb_error_value[kind];
    if (cb_action_mode[kind] == 2) {
        walk->action = n < cb_again_limit[kind] ? 2 : 0;
    } else if (cb_action_mode[kind] != 0) {
        walk->action = cb_action_mode[kind];
    }
    return 0;
}

static void record_cb(uint16_t code, int kind, void *entry, unsigned long addr,
                      unsigned long end, struct mm_walk *walk)
{
    record_event(code, (uint64_t)(uintptr_t)entry, addr, end);
    (void)kind;
    (void)walk;
}

static int cb_pgd(void *e, unsigned long a, unsigned long b, struct mm_walk *w)
{
    record_cb(CB_PGD, K_PGD, e, a, b, w);
    return finish_callback(K_PGD, w);
}
static int cb_p4d(void *e, unsigned long a, unsigned long b, struct mm_walk *w)
{
    record_cb(CB_P4D, K_P4D, e, a, b, w);
    return finish_callback(K_P4D, w);
}
static int cb_pud(void *e, unsigned long a, unsigned long b, struct mm_walk *w)
{
    record_cb(CB_PUD, K_PUD, e, a, b, w);
    return finish_callback(K_PUD, w);
}
static int cb_pmd(void *e, unsigned long a, unsigned long b, struct mm_walk *w)
{
    record_cb(CB_PMD, K_PMD, e, a, b, w);
    if (pte_mutate_mm_mode == 3)
        w->mm = init_mm;
    return finish_callback(K_PMD, w);
}
static int cb_pte(void *e, unsigned long a, unsigned long b, struct mm_walk *w)
{
    record_cb(CB_PTE, K_PTE, e, a, b, w);
    if (pte_mutate_mm_mode == 1)
        w->mm = init_mm;
    else if (pte_mutate_mm_mode == 2)
        w->mm = mm_storage;
    return finish_callback(K_PTE, w);
}
static int cb_hole(unsigned long a, unsigned long b, int depth, struct mm_walk *w)
{
    record_event(CB_HOLE, a, b, (uint64_t)(int64_t)depth);
    return finish_callback(K_HOLE, w);
}
static int cb_test(unsigned long a, unsigned long b, struct mm_walk *w)
{
    record_event(CB_TEST, a, b, (uint64_t)(uintptr_t)w->vma);
    return finish_callback(K_TEST, w);
}
static int cb_pre(unsigned long a, unsigned long b, struct mm_walk *w)
{
    record_event(CB_PRE, a, b, (uint64_t)(uintptr_t)w->vma);
    return finish_callback(K_PRE, w);
}
static void cb_post(struct mm_walk *w)
{
    record_event(CB_POST, (uint64_t)(uintptr_t)w->vma,
                 (uint64_t)(uintptr_t)w->mm, (uint64_t)w->action);
}
static int cb_install(unsigned long a, unsigned long b, void *new_pte, struct mm_walk *w)
{
    record_event(CB_INSTALL, a, b, 0x9e57);
    int rc = finish_callback(K_INSTALL, w);
    if (rc == 0)
        wr64(new_pte, 0, 0x777000 | USER_PTE_FLAGS_C);
    return rc;
}

static void set_ops(struct mm_walk_ops *ops, bool upper, bool pte, bool hole,
                    bool test, bool prepost, bool install)
{
    hz(ops, sizeof(*ops));
    if (upper) {
        ops->pgd_entry = cb_pgd;
        ops->p4d_entry = cb_p4d;
        ops->pud_entry = cb_pud;
        ops->pmd_entry = cb_pmd;
    }
    if (pte)
        ops->pte_entry = cb_pte;
    if (hole)
        ops->pte_hole = cb_hole;
    if (test)
        ops->test_walk = cb_test;
    if (prepost) {
        ops->pre_vma = cb_pre;
        ops->post_vma = cb_post;
    }
    if (install)
        ops->install_pte = cb_install;
    ops->walk_lock = 0;
}

/* ---- externally visible kernel-service implementations ----------------- */

static int alloc_fail_countdown;
static int alloc_error_value;
static bool alloc_fill = true;

void pgd_clear_bad(void *entry)
{
    record_event(EV_PGD_CLEAR, (uint64_t)(uintptr_t)entry, rd64(entry, 0), 0);
    wr64(entry, 0, 0);
}

void p4d_clear_bad(void *entry)
{
    record_event(EV_P4D_CLEAR, (uint64_t)(uintptr_t)entry, rd64(entry, 0), 0);
    wr64(entry, 0, 0);
}

static int alloc_common(int code, void *entry, unsigned long addr)
{
    record_event((uint16_t)code, (uint64_t)(uintptr_t)entry, addr, rd64(entry, 0));
    if (alloc_fail_countdown > 0) {
        alloc_fail_countdown--;
        return alloc_error_value;
    }
    if (alloc_fill)
        wr64(entry, 0, table_entry(new_table()));
    return 0;
}

int __p4d_alloc(void *mm, void *pgd, unsigned long addr)
{
    (void)mm;
    return alloc_common(EV_ALLOC_P4D, pgd, addr);
}
int __pud_alloc(void *mm, void *p4d, unsigned long addr)
{
    (void)mm;
    return alloc_common(EV_ALLOC_PUD, p4d, addr);
}
int __pmd_alloc(void *mm, void *pud, unsigned long addr)
{
    (void)mm;
    return alloc_common(EV_ALLOC_PMD, pud, addr);
}
int __pte_alloc(void *mm, void *pmd)
{
    (void)mm;
    return alloc_common(EV_ALLOC_PTE, pmd, 0);
}

static int map_fail_countdown;
static int lock_fail_countdown;

static void *pte_from_pmd(void *pmdp, unsigned long addr)
{
    uint64_t val = rd64(pmdp, 0);
    uint64_t mask = (val & 0x80) ? 0x0000ffffffe00000ULL : PTE_PFN_MASK_C;
    uint64_t base = (val & mask) + page_offset_base;
    return (void *)(uintptr_t)(base + ((addr >> 12) & 511) * 8);
}

void *__pte_offset_map(void *pmd, unsigned long addr, void *pmdvalp)
{
    record_event(EV_MAP, (uint64_t)(uintptr_t)pmd, addr, rd64(pmd, 0));
    if (pmdvalp)
        wr64(pmdvalp, 0, rd64(pmd, 0));
    if (map_fail_countdown > 0) {
        map_fail_countdown--;
        return NULL;
    }
    return pte_from_pmd(pmd, addr);
}

void *pte_offset_map_lock(void *mm, void *pmd, unsigned long addr, void *ptlp)
{
    (void)mm;
    record_event(EV_MAP_LOCK, (uint64_t)(uintptr_t)pmd, addr, rd64(pmd, 0));
    if (lock_fail_countdown > 0) {
        lock_fail_countdown--;
        return NULL;
    }
    wr64(ptlp, 0, 0x12345000);
    return pte_from_pmd(pmd, addr);
}

void _raw_spin_unlock(void *lock)
{
    record_event(EV_RAW_UNLOCK, (uint64_t)(uintptr_t)lock, 0, 0);
}

void preempt_schedule_thunk(void)
{
    record_event(EV_PREEMPT_THUNK, 0, 0, 0);
}

void vma_pgtable_walk_begin(void *vma)
{
    record_event(EV_VMA_BEGIN, (uint64_t)(uintptr_t)vma, 0, 0);
}
void vma_pgtable_walk_end(void *vma)
{
    record_event(EV_VMA_END, (uint64_t)(uintptr_t)vma, 0, 0);
}

int __vma_start_write(void *vma, int state)
{
    record_event(EV_VMA_STARTWRITE, (uint64_t)(uintptr_t)vma, (uint64_t)(int64_t)state, 0);
    void *mm = (void *)(uintptr_t)rd64(vma, 0x10);
    wr32(vma, 0x28, rd32(mm, 0xc8));
    return 0;
}

static uint64_t normal_page_script;
static bool normal_page_derive;

void *vm_normal_page(void *vma, unsigned long addr, uint64_t pte)
{
    record_event(EV_NORMAL_PAGE, (uint64_t)(uintptr_t)vma, addr, pte);
    if (normal_page_derive) {
        uint64_t pfn = (pte & PTE_PFN_MASK_C) >> 12;
        return (void *)(uintptr_t)(vmemmap_base + pfn * 64);
    }
    return (void *)(uintptr_t)normal_page_script;
}

/* VMA scripting. */
static uint32_t vma_count;
static bool find_vma_scan = true;

static void setup_vma(unsigned int n, unsigned long start, unsigned long end,
                      void *mm, uint64_t flags, uint64_t pgoff)
{
    hz(vma_storage[n], sizeof(vma_storage[n]));
    wr64(vma_storage[n], 0x00, start);
    wr64(vma_storage[n], 0x08, end);
    wr64(vma_storage[n], 0x10, (uint64_t)(uintptr_t)mm);
    wr64(vma_storage[n], 0x20, flags);
    wr32(vma_storage[n], 0x28, 0);
    wr64(vma_storage[n], 0x50, pgoff);
    wr32(vma_storage[n], 0x80, 1);
}

void *find_vma(void *mm, unsigned long start)
{
    record_event(EV_FIND_VMA, (uint64_t)(uintptr_t)mm, start, 0);
    if (!find_vma_scan)
        return NULL;
    for (uint32_t i = 0; i < vma_count; i++) {
        if (rd64(vma_storage[i], 0x10) != (uint64_t)(uintptr_t)mm)
            continue;
        if (rd64(vma_storage[i], 0x08) > start)
            return vma_storage[i];
    }
    return NULL;
}

static void *mapping_iter_scan(void *after, unsigned long first, unsigned long last)
{
    uint32_t begin = 0;
    if (after) {
        for (uint32_t i = 0; i < vma_count; i++) {
            if (vma_storage[i] == after) {
                begin = i + 1;
                break;
            }
        }
    }
    for (uint32_t i = begin; i < vma_count; i++) {
        uint64_t pg = rd64(vma_storage[i], 0x50);
        uint64_t pages = (rd64(vma_storage[i], 0x08) - rd64(vma_storage[i], 0x00)) >> 12;
        uint64_t end = pg + pages;
        if (end > first && pg <= last)
            return vma_storage[i];
    }
    return NULL;
}

void *mapping_rmap_tree_iter_first(void *mapping, unsigned long first, unsigned long last)
{
    record_event(EV_ITER_FIRST, (uint64_t)(uintptr_t)mapping, first, last);
    return mapping_iter_scan(NULL, first, last);
}

void *mapping_rmap_tree_iter_next(void *vma, unsigned long first, unsigned long last)
{
    record_event(EV_ITER_NEXT, (uint64_t)(uintptr_t)vma, first, last);
    return mapping_iter_scan(vma, first, last);
}

/* ---- reset/capture ----------------------------------------------------- */

static void reset_env(void)
{
    hz(boot_cpu_data, sizeof(boot_cpu_data));
    hz(task_storage, sizeof(task_storage));
    hz(mm_storage, sizeof(mm_storage));
    hz(init_mm, 256);
    hz(vma_storage, sizeof(vma_storage));
    hz(mapping_storage, sizeof(mapping_storage));
    hz(fw_storage, sizeof(fw_storage));
    hz(normal_page_storage, sizeof(normal_page_storage));
    hz(head_page_storage, sizeof(head_page_storage));
    hz(zero_page_storage, sizeof(zero_page_storage));
    hz(inner_ptes, sizeof(inner_ptes));
    clear_tables();
    clear_callback_script();

    const_current_task = (uint64_t)(uintptr_t)task_storage;
    __preempt_count = 2;
    wr64(task_storage, 0, 0);
    wr32(task_storage, 0x3f8, 0);

    page_offset_base = 0;
    vmemmap_base = (uint64_t)(uintptr_t)zero_page_storage;
    zero_page_pfn = 0;
    set_la57(true);

    /* mm->pgd and init_mm.pgd at +0x68; mm_lock_seq.sequence at +0xc8. */
    wr64(mm_storage, 0x68, (uint64_t)(uintptr_t)table_pool[0]);
    wr64(init_mm, 0x68, (uint64_t)(uintptr_t)table_pool[0]);
    wr32(mm_storage, 0xc8, 7);
    wr32(init_mm, 0xc8, 7);

    vma_count = 0;
    find_vma_scan = true;
    alloc_fail_countdown = 0;
    alloc_error_value = -12;
    alloc_fill = true;
    map_fail_countdown = 0;
    lock_fail_countdown = 0;
    normal_page_script = (uint64_t)(uintptr_t)normal_page_storage;
    normal_page_derive = false;

    event_count = 0;
    event_overflow = 0;
}

static void capture_tables(struct result *out)
{
    putv(out, (int64_t)table_pool_used);
    for (uint32_t i = 0; i < table_pool_used && i < 20; i++) {
        /* Capturing complete tables makes hole/install/final-entry divergence
         * visible without depending on a hand-picked slot subset. */
        for (uint32_t j = 0; j < 512; j++)
            putv(out, (int64_t)table_pool[i][j]);
    }
    for (uint32_t i = 0; i < 16; i++)
        putv(out, (int64_t)inner_ptes[i]);
}

static void capture_fw(struct result *out)
{
    for (uint32_t i = 0; i < sizeof(fw_storage) / 8; i++)
        putv(out, (int64_t)rd64(fw_storage, i * 8));
}

/* ---- exact helper matrices -------------------------------------------- */

static void sc_helpers(const struct implementation *impl, struct result *out)
{
    static const uint64_t vals[] = {
        0, 1, 0x20, 0x40, 0x60, 0x61, 0x63, 0x67,
        0x1000, 0x2000, 0xfff, 0x100000000ULL,
        0x8000000000000000ULL, 0xfff0000000000fffULL,
    };

    for (int l5 = 0; l5 <= 1; l5++) {
        set_la57(l5 != 0);
        for (uint32_t i = 0; i < sizeof(vals) / sizeof(vals[0]); i++) {
            uint64_t entry = vals[i];
            int rc = impl->pgd_none_or_clear_bad(&entry);
            putv(out, rc);
            putv(out, (int64_t)entry);
        }

        /* p4d_offset: folded mode returns the PGD itself; unfolded mode uses
         * the dynamic index/direct-map composition. */
        uint64_t pgd_entry = table_entry(table_pool[19]);
        for (uint32_t idx = 0; idx < 512; idx += 255) {
            unsigned long addr = (unsigned long)idx << 39;
            void *p = impl->p4d_offset(&pgd_entry, addr);
            putv(out, (int64_t)(uintptr_t)p);
        }
        unsigned long high = 511UL << 39;
        putv(out, (int64_t)(uintptr_t)impl->p4d_offset(&pgd_entry, high));
    }

    for (uint32_t bit = 0; bit < 2; bit++) {
        wr64(task_storage, 0, (uint64_t)bit << 27);
        putv(out, impl->test_ti(task_storage));
    }
    set_la57(true);
}

/* ---- PTE-inner state machine ------------------------------------------ */

static void sc_pte_inner(const struct implementation *impl, struct result *out)
{
    struct mm_walk_ops ops;
    struct mm_walk walk;
    unsigned long base = 0x0000001000000000UL;

    set_ops(&ops, false, true, false, false, false, false);
    hz(&walk, sizeof(walk));
    walk.ops = &ops;
    walk.mm = mm_storage;

    /* One-, three-, and eight-page ranges with mixed entry values. */
    for (uint32_t pi = 0; pi < 3; pi++) {
        const uint32_t pages = pi == 0 ? 1 : (pi == 1 ? 3 : 8);
        hz(inner_ptes, sizeof(inner_ptes));
        for (uint32_t i = 0; i < 8; i++)
            inner_ptes[i] = ((uint64_t)(0x200 + i) << 12) | USER_PTE_FLAGS_C;
        clear_callback_script();
        int rc = impl->walk_pte_inner(inner_ptes, base, base + pages * PAGE_SIZE_C, &walk);
        putv(out, rc);
        putv(out, (int64_t)cb_calls[K_PTE]);
    }

    /* Error at the second PTE callback terminates immediately. */
    hz(inner_ptes, sizeof(inner_ptes));
    for (uint32_t i = 0; i < 8; i++)
        inner_ptes[i] = ((uint64_t)(0x200 + i) << 12) | USER_PTE_FLAGS_C;
    clear_callback_script();
    cb_error_at[K_PTE] = 1;
    cb_error_value[K_PTE] = -5;
    putv(out, impl->walk_pte_inner(inner_ptes, base, base + 4 * PAGE_SIZE_C, &walk));
    putv(out, (int64_t)cb_calls[K_PTE]);

    /* install_pte is consulted only for none entries; successful installs are
     * written back, and existing entries continue through pte_entry. */
    set_ops(&ops, false, true, false, false, false, true);
    hz(inner_ptes, sizeof(inner_ptes));
    inner_ptes[0] = 0;
    inner_ptes[1] = 0x201000 | USER_PTE_FLAGS_C;
    inner_ptes[2] = 0x60; /* KNL erratum bits do not count as none. */
    inner_ptes[3] = 0;
    clear_callback_script();
    putv(out, impl->walk_pte_inner(inner_ptes, base, base + 4 * PAGE_SIZE_C, &walk));
    putv(out, (int64_t)cb_calls[K_INSTALL]);
    putv(out, (int64_t)cb_calls[K_PTE]);

    /* Install failure prevents the writeback and propagates the error. */
    hz(inner_ptes, sizeof(inner_ptes));
    clear_callback_script();
    install_script[0] = -12;
    install_script_len = 1;
    putv(out, impl->walk_pte_inner(inner_ptes, base, base + 3 * PAGE_SIZE_C, &walk));
    capture_tables(out);
}

/* ---- full multi-level walker state machine ----------------------------- */

static void reset_case_state(bool l5)
{
    clear_tables();
    clear_callback_script();
    hz(fw_storage, sizeof(fw_storage));
    hz(vma_storage, sizeof(vma_storage));
    set_la57(l5);
    page_offset_base = 0;
    vmemmap_base = (uint64_t)(uintptr_t)zero_page_storage;
    zero_page_pfn = 0;
    wr64(mm_storage, 0x68, (uint64_t)(uintptr_t)table_pool[0]);
    wr64(init_mm, 0x68, (uint64_t)(uintptr_t)table_pool[0]);
    wr32(mm_storage, 0xc8, 7);
    wr32(init_mm, 0xc8, 7);
    __preempt_count = 2;
    alloc_fail_countdown = 0;
    alloc_error_value = -12;
    alloc_fill = true;
    map_fail_countdown = 0;
    lock_fail_countdown = 0;
    normal_page_script = (uint64_t)(uintptr_t)normal_page_storage;
    normal_page_derive = false;
    find_vma_scan = true;
}

static void init_walk(struct mm_walk *walk, struct mm_walk_ops *ops, bool no_vma)
{
    hz(walk, sizeof(*walk));
    walk->ops = ops;
    walk->mm = mm_storage;
    walk->vma = no_vma ? NULL : vma_storage[0];
    walk->no_vma = no_vma;
    walk->private = (void *)0x51515151;
}

static void sc_walk_tables(const struct implementation *impl, struct result *out)
{
    struct mm_walk_ops ops;
    struct mm_walk walk;
    const unsigned long base = 0x00000000001ff000UL; /* crosses a 2 MiB PMD boundary */
    const unsigned long end = base + 3 * PAGE_SIZE_C;

    for (int l5i = 0; l5i < 2; l5i++) {
        bool l5 = l5i != 0;
        reset_case_state(l5);
        setup_vma(0, base, end, mm_storage, 0, base >> 12);
        vma_count = 1;
        wire_range(base, end, USER_PTE_FLAGS_C);

        /* Fully populated range: every upper-level and PTE callback is exact. */
        set_ops(&ops, true, true, true, false, false, false);
        init_walk(&walk, &ops, false);
        int rc = impl->walk_pgd(base, end, &walk);
        putv(out, rc);
        putv(out, (int64_t)cb_calls[K_PGD]);
        putv(out, (int64_t)cb_calls[K_P4D]);
        putv(out, (int64_t)cb_calls[K_PUD]);
        putv(out, (int64_t)cb_calls[K_PMD]);
        putv(out, (int64_t)cb_calls[K_PTE]);

        /* Missing-entry holes at every level, including runtime-folded depth. */
        for (int level = 0; level <= 4; level++) {
            reset_case_state(l5);
            setup_vma(0, base, base + PAGE_SIZE_C, mm_storage, 0, base >> 12);
            vma_count = 1;
            wire_range(base, base + PAGE_SIZE_C, USER_PTE_FLAGS_C);
            uint64_t *ep = entry_ptr_for(base, (unsigned int)level);
            uint64_t saved = *ep;
            *ep = 0;
            set_ops(&ops, true, true, true, false, false, false);
            init_walk(&walk, &ops, false);
            rc = impl->walk_pgd(base, base + PAGE_SIZE_C, &walk);
            putv(out, level);
            putv(out, rc);
            putv(out, (int64_t)cb_calls[K_HOLE]);
            *ep = saved;
        }

        /* ACTION_CONTINUE at PMD and PUD skips lower descent but advances. */
        for (int kind = K_PUD; kind <= K_PMD; kind++) {
            reset_case_state(l5);
            setup_vma(0, base, end, mm_storage, 0, base >> 12);
            vma_count = 1;
            wire_range(base, end, USER_PTE_FLAGS_C);
            set_ops(&ops, true, true, true, false, false, false);
            cb_action_mode[kind] = 1;
            init_walk(&walk, &ops, false);
            rc = impl->walk_pgd(base, end, &walk);
            putv(out, kind);
            putv(out, rc);
            putv(out, (int64_t)cb_calls[K_PTE]);
        }

        /* One ACTION_AGAIN retry at the PMD callback repeats exactly once. */
        reset_case_state(l5);
        setup_vma(0, base, base + PAGE_SIZE_C, mm_storage, 0, base >> 12);
        vma_count = 1;
        wire_range(base, base + PAGE_SIZE_C, USER_PTE_FLAGS_C);
        set_ops(&ops, true, true, true, false, false, false);
        cb_action_mode[K_PMD] = 2;
        cb_again_limit[K_PMD] = 1;
        init_walk(&walk, &ops, false);
        rc = impl->walk_pgd(base, base + PAGE_SIZE_C, &walk);
        putv(out, rc);
        putv(out, (int64_t)cb_calls[K_PMD]);
        putv(out, (int64_t)cb_calls[K_PTE]);

        /* Upper-level callback errors propagate without lower descent. */
        reset_case_state(l5);
        setup_vma(0, base, end, mm_storage, 0, base >> 12);
        vma_count = 1;
        wire_range(base, end, USER_PTE_FLAGS_C);
        set_ops(&ops, true, true, true, false, false, false);
        cb_error_at[K_PUD] = 0;
        cb_error_value[K_PUD] = -13;
        init_walk(&walk, &ops, false);
        rc = impl->walk_pgd(base, end, &walk);
        putv(out, rc);
        putv(out, (int64_t)cb_calls[K_PMD]);

        /* install-only walk allocates missing upper tables and installs PTEs. */
        reset_case_state(l5);
        setup_vma(0, base, end, mm_storage, 0, base >> 12);
        vma_count = 1;
        table_pool_used = 1; /* root exists, all lower levels missing */
        set_ops(&ops, false, true, false, false, false, true);
        init_walk(&walk, &ops, false);
        rc = impl->walk_pgd(base, end, &walk);
        putv(out, rc);
        putv(out, (int64_t)cb_calls[K_INSTALL]);
        putv(out, (int64_t)cb_calls[K_PTE]);
        capture_tables(out);

        /* First allocation failure propagates before any lower-level work. */
        reset_case_state(l5);
        setup_vma(0, base, end, mm_storage, 0, base >> 12);
        vma_count = 1;
        table_pool_used = 1;
        alloc_fail_countdown = 1;
        alloc_error_value = -12;
        set_ops(&ops, false, true, false, false, false, true);
        init_walk(&walk, &ops, false);
        putv(out, impl->walk_pgd(base, end, &walk));

        /* no_vma user mapping uses __pte_offset_map and re-evaluates walk->mm
         * after the opaque PTE callback before deciding on pte_unmap. */
        for (int mutate = 0; mutate <= 2; mutate++) {
            reset_case_state(l5);
            wire_range(base, base + PAGE_SIZE_C, USER_PTE_FLAGS_C);
            set_ops(&ops, false, true, false, false, false, false);
            pte_mutate_mm_mode = mutate;
            init_walk(&walk, &ops, true);
            rc = impl->walk_pgd(base, base + PAGE_SIZE_C, &walk);
            putv(out, mutate);
            putv(out, rc);
            putv(out, (int64_t)__preempt_count);
        }

        /* init_mm no_vma uses pte_offset_kernel without the mapping extern. */
        reset_case_state(l5);
        wire_range(base, base + PAGE_SIZE_C, USER_PTE_FLAGS_C);
        set_ops(&ops, false, true, false, false, false, false);
        init_walk(&walk, &ops, true);
        walk.mm = init_mm;
        rc = impl->walk_pgd(base, base + PAGE_SIZE_C, &walk);
        putv(out, rc);

        /* A transient pte_offset_map_lock failure sets ACTION_AGAIN and the
         * successful retry performs the PTE callback. */
        reset_case_state(l5);
        setup_vma(0, base, base + PAGE_SIZE_C, mm_storage, 0, base >> 12);
        vma_count = 1;
        wire_range(base, base + PAGE_SIZE_C, USER_PTE_FLAGS_C);
        set_ops(&ops, true, true, true, false, false, false);
        lock_fail_countdown = 1;
        init_walk(&walk, &ops, false);
        rc = impl->walk_pgd(base, base + PAGE_SIZE_C, &walk);
        putv(out, rc);
        putv(out, (int64_t)cb_calls[K_PTE]);
    }
}

/* ---- public VMA-walk wrappers and hole/test/pre/post control ------------ */

static void sc_public_vma(const struct implementation *impl, struct result *out)
{
    struct mm_walk_ops ops;

    /* Public install_pte rejection precedes all unsafe range/mm validation. */
    reset_case_state(true);
    set_ops(&ops, false, true, false, false, false, true);
    putv(out, impl->walk_page_range(NULL, 0x2000, 0x1000, &ops, NULL));
    set_ops(&ops, false, true, false, false, false, false);
    putv(out, impl->walk_page_range(NULL, 0x1000, 0x2000, &ops, NULL));
    putv(out, impl->walk_page_range(mm_storage, 0x2000, 0x1000, &ops, NULL));

    /* Hole/VMA transitions with positive test_walk skips: leading hole,
     * first VMA, middle hole, second VMA, trailing hole. */
    reset_case_state(true);
    setup_vma(0, 0x2000, 0x4000, mm_storage, 0, 2);
    setup_vma(1, 0x6000, 0x7000, mm_storage, 0, 6);
    vma_count = 2;
    set_ops(&ops, false, true, true, true, false, false);
    test_script[0] = test_script[1] = test_script[2] = test_script[3] = 1;
    test_script_len = 4;
    putv(out, impl->walk_page_range(mm_storage, 0x1000, 0x8000, &ops, (void *)0x1234));
    putv(out, (int64_t)cb_calls[K_HOLE]);
    putv(out, (int64_t)cb_calls[K_TEST]);

    /* Negative test_walk aborts before holes following the first VMA. */
    reset_case_state(true);
    setup_vma(0, 0x2000, 0x4000, mm_storage, 0, 2);
    setup_vma(1, 0x6000, 0x7000, mm_storage, 0, 6);
    vma_count = 2;
    set_ops(&ops, false, true, true, true, false, false);
    test_script[0] = -5;
    test_script_len = 1;
    putv(out, impl->walk_page_range(mm_storage, 0x1000, 0x8000, &ops, NULL));

    /* A zero test enters pre_vma/table walk/post_vma for a populated VMA. */
    reset_case_state(true);
    setup_vma(0, 0x2000, 0x3000, mm_storage, 0, 2);
    vma_count = 1;
    wire_range(0x2000, 0x3000, USER_PTE_FLAGS_C);
    set_ops(&ops, true, true, true, true, true, false);
    test_script[0] = 0;
    test_script_len = 1;
    pre_script[0] = 0;
    pre_script_len = 1;
    putv(out, impl->walk_page_range(mm_storage, 0x2000, 0x3000, &ops, NULL));
    putv(out, (int64_t)cb_calls[K_PTE]);

    /* pre_vma error suppresses both the table walk and post_vma. */
    reset_case_state(true);
    setup_vma(0, 0x2000, 0x3000, mm_storage, 0, 2);
    vma_count = 1;
    wire_range(0x2000, 0x3000, USER_PTE_FLAGS_C);
    set_ops(&ops, true, true, true, true, true, false);
    test_script[0] = 0;
    test_script_len = 1;
    pre_script[0] = -9;
    pre_script_len = 1;
    putv(out, impl->walk_page_range(mm_storage, 0x2000, 0x3000, &ops, NULL));

    /* PFNMAP fallback delegates to pte_hole with depth -1 and skips the VMA
     * when the hole callback succeeds. */
    reset_case_state(true);
    setup_vma(0, 0x2000, 0x3000, mm_storage, 1UL << 10, 2);
    vma_count = 1;
    set_ops(&ops, true, true, true, false, false, false);
    putv(out, impl->walk_page_range(mm_storage, 0x2000, 0x3000, &ops, NULL));
    putv(out, (int64_t)cb_calls[K_PTE]);

    /* PGWALK_WRLOCK invokes the exact extern slow path when vm_lock_seq does
     * not match mm_lock_seq; the other lock modes remain executable. */
    for (int lock = 0; lock <= 3; lock++) {
        reset_case_state(true);
        setup_vma(0, 0x2000, 0x3000, mm_storage, 0, 2);
        wr32(vma_storage[0], 0x28, 0);
        wr32(mm_storage, 0xc8, 9);
        vma_count = 1;
        set_ops(&ops, false, true, true, true, false, false);
        ops.walk_lock = lock;
        test_script[0] = 1;
        test_script_len = 1;
        putv(out, lock);
        putv(out, impl->walk_page_range(mm_storage, 0x2000, 0x3000, &ops, NULL));
    }

    /* VMA-range wrappers expose exact boundary/null-mm validation. */
    reset_case_state(true);
    setup_vma(0, 0x2000, 0x4000, mm_storage, 0, 2);
    set_ops(&ops, false, true, true, true, false, false);
    test_script[0] = 1;
    test_script_len = 1;
    putv(out, impl->walk_vma_range(vma_storage[0], 0x3000, 0x2000, &ops, NULL));
    putv(out, impl->walk_vma_range(vma_storage[0], 0x1000, 0x3000, &ops, NULL));
    putv(out, impl->walk_vma_range(vma_storage[0], 0x3000, 0x5000, &ops, NULL));
    putv(out, impl->walk_vma_range(vma_storage[0], 0x2000, 0x3000, &ops, NULL));
    putv(out, impl->walk_vma(vma_storage[0], &ops, NULL));

    /* In the public VMA wrappers install_pte is rejected before dereference or
     * boundary validation; unsafe wrappers retain it. */
    set_ops(&ops, false, true, true, true, false, true);
    putv(out, impl->walk_vma_range(vma_storage[0], 0x1000, 0x2000, &ops, NULL));
    putv(out, impl->walk_vma_unsafe(vma_storage[0], 0x1000, 0x2000, &ops, NULL));
}

/* ---- kernel/debug walkers ---------------------------------------------- */

static void sc_kernel_debug(const struct implementation *impl, struct result *out)
{
    struct mm_walk_ops ops;
    const unsigned long base = 0x0000000000300000UL;
    const unsigned long end = base + 2 * PAGE_SIZE_C;

    reset_case_state(true);
    wire_range(base, end, USER_PTE_FLAGS_C);
    set_ops(&ops, false, true, false, false, false, false);

    /* Kernel lockless uses init_mm and no_vma composition. */
    putv(out, impl->walk_kernel_lockless(base, end, &ops, table_pool[0], (void *)0x77));
    putv(out, (int64_t)cb_calls[K_PTE]);
    putv(out, impl->walk_kernel_lockless(end, base, &ops, table_pool[0], NULL));
    set_ops(&ops, false, true, false, false, false, true);
    putv(out, impl->walk_kernel_lockless(base, end, &ops, table_pool[0], NULL));
    set_ops(&ops, false, true, false, false, false, false);

    /* Locked wrapper adds only the volatile init-mm assertion load. */
    clear_callback_script();
    putv(out, impl->walk_kernel(base, end, &ops, table_pool[0], NULL));

    /* Debug walker uses explicit mm+pgd, no_vma true, and exact validation. */
    reset_case_state(true);
    wire_range(base, end, USER_PTE_FLAGS_C);
    set_ops(&ops, false, true, false, false, false, false);
    putv(out, impl->walk_debug(mm_storage, base, end, &ops, table_pool[0], NULL));
    putv(out, (int64_t)cb_calls[K_PTE]);
    putv(out, impl->walk_debug(mm_storage, end, base, &ops, table_pool[0], NULL));
    set_ops(&ops, false, true, false, false, false, true);
    putv(out, impl->walk_debug(mm_storage, base, end, &ops, table_pool[0], NULL));
}

/* ---- address_space mapping walk and clipping ---------------------------- */

static void sc_mapping(const struct implementation *impl, struct result *out)
{
    struct mm_walk_ops ops;

    reset_case_state(true);
    set_ops(&ops, false, true, false, false, false, true);
    putv(out, impl->walk_mapping(mapping_storage, 0, 1, &ops, NULL));

    /* Two VMAs in reverse-mapping order.  The first is clipped by the index
     * window; the second is reached only when no error/positive stop occurs. */
    setup_vma(0, 0x2000, 0x5000, mm_storage, 0, 10); /* pgoffs 10..12 */
    setup_vma(1, 0x8000, 0x9000, mm_storage, 0, 20); /* pgoff 20 */
    vma_count = 2;

    /* test_walk zero admits the first VMA; pre_vma observes the clipped byte
     * range and returns a positive caller-defined value, stopping iteration. */
    reset_case_state(true);
    setup_vma(0, 0x2000, 0x5000, mm_storage, 0, 10);
    setup_vma(1, 0x8000, 0x9000, mm_storage, 0, 20);
    vma_count = 2;
    set_ops(&ops, true, true, true, true, true, false);
    test_script[0] = 0;
    test_script_len = 1;
    pre_script[0] = 7;
    pre_script_len = 1;
    putv(out, impl->walk_mapping(mapping_storage, 9, 3, &ops, (void *)0x99));
    putv(out, (int64_t)cb_calls[K_TEST]);

    /* Positive test_walk is converted to success and stops immediately. */
    reset_case_state(true);
    setup_vma(0, 0x2000, 0x5000, mm_storage, 0, 10);
    setup_vma(1, 0x8000, 0x9000, mm_storage, 0, 20);
    vma_count = 2;
    set_ops(&ops, true, true, true, true, false, false);
    test_script[0] = 1;
    test_script_len = 1;
    putv(out, impl->walk_mapping(mapping_storage, 0, 30, &ops, NULL));

    /* Negative test_walk propagates and likewise stops iteration. */
    reset_case_state(true);
    setup_vma(0, 0x2000, 0x5000, mm_storage, 0, 10);
    setup_vma(1, 0x8000, 0x9000, mm_storage, 0, 20);
    vma_count = 2;
    set_ops(&ops, true, true, true, true, false, false);
    test_script[0] = -17;
    test_script_len = 1;
    putv(out, impl->walk_mapping(mapping_storage, 0, 30, &ops, NULL));

    /* Disjoint windows exercise iter_first/iter_next cursors, including the
     * zero-length wraparound edge and a window hitting only the second VMA. */
    for (uint32_t c = 0; c < 3; c++) {
        reset_case_state(true);
        setup_vma(0, 0x2000, 0x5000, mm_storage, 0, 10);
        setup_vma(1, 0x8000, 0x9000, mm_storage, 0, 20);
        vma_count = 2;
        set_ops(&ops, true, true, true, true, false, false);
        test_script[0] = test_script[1] = 1;
        test_script_len = 2;
        unsigned long first = c == 0 ? 0 : (c == 1 ? 19 : 5);
        unsigned long nr = c == 0 ? 0 : (c == 1 ? 2 : 1);
        putv(out, c);
        putv(out, impl->walk_mapping(mapping_storage, first, nr, &ops, NULL));
    }
}

/* ---- folio_walk_start table/zeropage/compound-head matrix --------------- */

static void folio_case(struct implementation const *impl, struct result *out,
                       bool l5, const char *tag)
{
    (void)tag;
    struct mm_walk_ops unused_ops;
    (void)unused_ops;
    const unsigned long addr = 0x0000000000403000UL;

    reset_case_state(l5);
    setup_vma(0, addr & ~(PAGE_SIZE_C - 1), (addr & ~(PAGE_SIZE_C - 1)) + 2 * PAGE_SIZE_C,
              mm_storage, 0, 0);
    vma_count = 1;

    /* Out-of-range failure balances begin/end without touching tables. */
    putv(out, (int64_t)(uintptr_t)impl->folio_start(fw_storage, vma_storage[0],
                                                    (addr & ~(PAGE_SIZE_C - 1)) - 1, 0));
    capture_fw(out);

    /* Normal present PTE: vm_normal_page succeeds, PTL remains held, and
     * compound_info bit zero controls page-vs-head return. */
    for (int compound = 0; compound <= 1; compound++) {
        reset_case_state(l5);
        setup_vma(0, addr & ~(PAGE_SIZE_C - 1), (addr & ~(PAGE_SIZE_C - 1)) + 2 * PAGE_SIZE_C,
                  mm_storage, 0, 0);
        vma_count = 1;
        uint64_t *pte = wire_page(addr);
        *pte = 0x321000 | USER_PTE_FLAGS_C;
        normal_page_script = (uint64_t)(uintptr_t)normal_page_storage;
        if (compound)
            wr64(normal_page_storage, 8, (uint64_t)(uintptr_t)head_page_storage | 1);
        hz(fw_storage, sizeof(fw_storage));
        putv(out, compound);
        putv(out, (int64_t)(uintptr_t)impl->folio_start(fw_storage, vma_storage[0], addr, 0));
        capture_fw(out);
    }

    /* Zero-page opt-in matrix.  vm_normal_page is externally null; pte_pfn
     * inversion and zero_page_pfn comparison are object behavior. */
    static const uint64_t zvals[] = {
        0x67,              /* present raw pfn zero */
        0x100 | 0x4,       /* protnone raw low encoding */
        0x1000 | 0x67,     /* present nonzero pfn */
        0xfffffffffffff000ULL | 0x100, /* protnone-inverted zero-pfn encoding */
    };
    for (uint32_t zi = 0; zi < sizeof(zvals) / sizeof(zvals[0]); zi++) {
        for (int flag = 0; flag <= 1; flag++) {
            reset_case_state(l5);
            setup_vma(0, addr & ~(PAGE_SIZE_C - 1), (addr & ~(PAGE_SIZE_C - 1)) + 2 * PAGE_SIZE_C,
                      mm_storage, 0, 0);
            vma_count = 1;
            uint64_t *pte = wire_page(addr);
            *pte = zvals[zi];
            normal_page_script = 0;
            zero_page_pfn = 0;
            vmemmap_base = (uint64_t)(uintptr_t)zero_page_storage;
            hz(fw_storage, sizeof(fw_storage));
            putv(out, (int64_t)zi);
            putv(out, flag);
            putv(out, (int64_t)(uintptr_t)impl->folio_start(fw_storage, vma_storage[0], addr, flag));
            capture_fw(out);
        }
    }

    /* Nonzero zero_page_pfn exercises vmemmap_base + pfn*64 arithmetic. */
    reset_case_state(l5);
    setup_vma(0, addr & ~(PAGE_SIZE_C - 1), (addr & ~(PAGE_SIZE_C - 1)) + 2 * PAGE_SIZE_C,
              mm_storage, 0, 0);
    vma_count = 1;
    uint64_t *pte = wire_page(addr);
    *pte = (3UL << 12) | USER_PTE_FLAGS_C;
    normal_page_script = 0;
    zero_page_pfn = 3;
    vmemmap_base = (uint64_t)(uintptr_t)zero_page_storage - 3 * 64;
    hz(fw_storage, sizeof(fw_storage));
    putv(out, (int64_t)(uintptr_t)impl->folio_start(fw_storage, vma_storage[0], addr, 1));
    capture_fw(out);

    /* Absent entries at each level fail without a stale success result. */
    for (int level = 0; level <= 4; level++) {
        reset_case_state(l5);
        setup_vma(0, addr & ~(PAGE_SIZE_C - 1), (addr & ~(PAGE_SIZE_C - 1)) + 2 * PAGE_SIZE_C,
                  mm_storage, 0, 0);
        vma_count = 1;
        uint64_t *pte2 = wire_page(addr);
        *pte2 = 0x321000 | USER_PTE_FLAGS_C;
        uint64_t *ep = entry_ptr_for(addr, (unsigned int)level);
        uint64_t saved = *ep;
        *ep = 0;
        hz(fw_storage, sizeof(fw_storage));
        putv(out, level);
        putv(out, (int64_t)(uintptr_t)impl->folio_start(fw_storage, vma_storage[0], addr, 0));
        capture_fw(out);
        *ep = saved;
    }

    /* A bad p4d entry invokes the exact clear-bad extern and fails. */
    reset_case_state(l5);
    setup_vma(0, addr & ~(PAGE_SIZE_C - 1), (addr & ~(PAGE_SIZE_C - 1)) + 2 * PAGE_SIZE_C,
              mm_storage, 0, 0);
    vma_count = 1;
    (void)wire_page(addr);
    uint64_t *p4de = entry_ptr_for(addr, 1);
    *p4de = 0x8;
    hz(fw_storage, sizeof(fw_storage));
    putv(out, (int64_t)(uintptr_t)impl->folio_start(fw_storage, vma_storage[0], addr, 0));

    /* Transient pte lock failure is a plain not-found result here (unlike the
     * retrying generic walker) and therefore balances begin/end exactly once. */
    reset_case_state(l5);
    setup_vma(0, addr & ~(PAGE_SIZE_C - 1), (addr & ~(PAGE_SIZE_C - 1)) + 2 * PAGE_SIZE_C,
              mm_storage, 0, 0);
    vma_count = 1;
    uint64_t *pte3 = wire_page(addr);
    *pte3 = 0x321000 | USER_PTE_FLAGS_C;
    lock_fail_countdown = 1;
    hz(fw_storage, sizeof(fw_storage));
    putv(out, (int64_t)(uintptr_t)impl->folio_start(fw_storage, vma_storage[0], addr, 0));
}

static void sc_folio(const struct implementation *impl, struct result *out)
{
    folio_case(impl, out, false, "l4");
    folio_case(impl, out, true, "l5");
}


/* ---- task-size personality composition and direct lock helpers ---------- */

static uint32_t count_event_code(uint16_t code)
{
    uint32_t n = event_count < MAX_EVENTS ? event_count : MAX_EVENTS;
    uint32_t c = 0;
    for (uint32_t i = 0; i < n; i++)
        if (events[i].code == code)
            c++;
    return c;
}

static void sc_tasksize_locks(const struct implementation *impl, struct result *out)
{
    struct mm_walk_ops ops;
    struct mm_walk walk;
    const unsigned long addr = 0x00000000c0001000UL;

    for (int l5i = 0; l5i < 2; l5i++) {
        bool l5 = l5i != 0;
        for (int mode = 0; mode < 3; mode++) {
            reset_case_state(l5);
            wire_range(addr, addr + PAGE_SIZE_C, USER_PTE_FLAGS_C);
            set_ops(&ops, false, true, false, false, false, false);
            init_walk(&walk, &ops, true);
            wr64(task_storage, 0, mode == 0 ? 0 : (1ULL << 27));
            wr32(task_storage, 0x3f8, mode == 2 ? 0x08000000U : 0);
            uint32_t before = count_event_code(EV_MAP);
            int rc = impl->walk_pgd(addr, addr + PAGE_SIZE_C, &walk);
            uint32_t maps = count_event_code(EV_MAP) - before;
            putv(out, l5i);
            putv(out, mode);
            putv(out, rc);
            putv(out, (int64_t)maps);
            /* Only TIF_ADDR32+ADDR_LIMIT_3GB makes this address kernel-side. */
            require_true(maps == (mode == 2 ? 0 : 1), "TASK_SIZE map/kernel selection");
        }
    }

    /* Direct process_vma_walk_lock modes: write-lock mismatch calls the exact
     * extern; an already-matching sequence number and non-write modes do not. */
    for (int lock = 0; lock <= 3; lock++) {
        for (int match = 0; match <= 1; match++) {
            reset_case_state(true);
            setup_vma(0, 0x2000, 0x3000, mm_storage, 0, 2);
            wr32(mm_storage, 0xc8, 9);
            wr32(vma_storage[0], 0x28, match ? 9 : 0);
            impl->process_vma(vma_storage[0], lock);
            putv(out, lock);
            putv(out, match);
            putv(out, (int64_t)rd32(vma_storage[0], 0x28));
        }
    }
}

/* ---- __walk_page_range pre/post/error composition ----------------------- */

static void sc_walk_impl(const struct implementation *impl, struct result *out)
{
    struct mm_walk_ops ops;
    struct mm_walk walk;
    const unsigned long base = 0x0000000000500000UL;
    const unsigned long end = base + PAGE_SIZE_C;

    /* A table-walk error still reaches post_vma; post cannot alter err. */
    reset_case_state(true);
    setup_vma(0, base, end, mm_storage, 0, base >> 12);
    vma_count = 1;
    wire_range(base, end, USER_PTE_FLAGS_C);
    set_ops(&ops, true, true, true, false, true, false);
    cb_error_at[K_PTE] = 0;
    cb_error_value[K_PTE] = -5;
    pre_script[0] = 0;
    pre_script_len = 1;
    init_walk(&walk, &ops, false);
    int rc = impl->walk_impl(base, end, &walk);
    putv(out, rc);
    putv(out, (int64_t)cb_calls[K_PRE]);
    require_true(rc == -5, "post-preserving table error return");

    /* Positive pre_vma is propagated exactly and suppresses the walk/post. */
    reset_case_state(true);
    setup_vma(0, base, end, mm_storage, 0, base >> 12);
    vma_count = 1;
    wire_range(base, end, USER_PTE_FLAGS_C);
    set_ops(&ops, true, true, true, false, true, false);
    pre_script[0] = 3;
    pre_script_len = 1;
    init_walk(&walk, &ops, false);
    putv(out, impl->walk_impl(base, end, &walk));

    /* Internal unsafe mm walk retains install_pte permission end-to-end. */
    reset_case_state(true);
    setup_vma(0, base, end, mm_storage, 0, base >> 12);
    vma_count = 1;
    table_pool_used = 1;
    set_ops(&ops, false, true, false, false, false, true);
    putv(out, impl->walk_mm_unsafe(mm_storage, base, end, &ops, NULL));
    putv(out, (int64_t)cb_calls[K_INSTALL]);
    capture_tables(out);
}

/* ---- scenario driver ---------------------------------------------------- */

static const struct implementation oracle_impl = {
    .name = "oracle",
    .walk_page_test = oracle_walk_page_test,
    .process_vma = oracle_process_vma_walk_lock,
    .pgd_none_or_clear_bad = oracle_pgd_none_or_clear_bad,
    .test_ti = oracle_test_ti_constprop_alias,
    .p4d_offset = oracle_p4d_offset,
    .walk_pte_inner = oracle_walk_pte_range_inner,
    .walk_pgd = oracle_walk_pgd_range,
    .walk_impl = oracle___walk_page_range,
    .walk_mm_unsafe = oracle_walk_page_range_mm_unsafe,
    .walk_page_range = oracle_walk_page_range,
    .walk_kernel_lockless = oracle_walk_kernel_page_table_range_lockless,
    .walk_kernel = oracle_walk_kernel_page_table_range,
    .walk_debug = oracle_walk_page_range_debug,
    .walk_vma_unsafe = oracle_walk_page_range_vma_unsafe,
    .walk_vma_range = oracle_walk_page_range_vma,
    .walk_vma = oracle_walk_page_vma,
    .walk_mapping = oracle_walk_page_mapping,
    .folio_start = oracle_folio_walk_start,
};

static const struct implementation rust_impl = {
    .name = "rust",
    .walk_page_test = walk_page_test,
    .process_vma = process_vma_walk_lock,
    .pgd_none_or_clear_bad = pgd_none_or_clear_bad,
    .test_ti = test_ti_constprop_alias,
    .p4d_offset = p4d_offset,
    .walk_pte_inner = walk_pte_range_inner,
    .walk_pgd = walk_pgd_range,
    .walk_impl = __walk_page_range,
    .walk_mm_unsafe = walk_page_range_mm_unsafe,
    .walk_page_range = walk_page_range,
    .walk_kernel_lockless = walk_kernel_page_table_range_lockless,
    .walk_kernel = walk_kernel_page_table_range,
    .walk_debug = walk_page_range_debug,
    .walk_vma_unsafe = walk_page_range_vma_unsafe,
    .walk_vma_range = walk_page_range_vma,
    .walk_vma = walk_page_vma,
    .walk_mapping = walk_page_mapping,
    .folio_start = folio_walk_start,
};

typedef void (*scenario_fn)(const struct implementation *, struct result *);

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
    fprintf(stderr, "scenario %-28s values=%u events=%u\n",
            name, oracle->nr_values, event_count);
    free(oracle);
    free(rust);
}

int main(void)
{
    run_scenario("helpers", sc_helpers);
    run_scenario("pte-inner", sc_pte_inner);
    run_scenario("walk-tables", sc_walk_tables);
    run_scenario("public-vma", sc_public_vma);
    run_scenario("kernel-debug", sc_kernel_debug);
    run_scenario("mapping", sc_mapping);
    run_scenario("tasksize-locks", sc_tasksize_locks);
    run_scenario("walk-impl", sc_walk_impl);
    run_scenario("folio", sc_folio);

    if (failures) {
        fprintf(stderr, "pagewalk differential FAIL: checks=%llu failures=%llu\n",
                (unsigned long long)checks, (unsigned long long)failures);
        return 1;
    }
    fprintf(stderr, "pagewalk differential PASS: checks=%llu failures=0\n",
            (unsigned long long)checks);
    return 0;
}
