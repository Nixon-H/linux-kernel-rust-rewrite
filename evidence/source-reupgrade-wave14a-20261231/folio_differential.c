// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential harness for mm/folio.  Executes the renamed GCC
 * oracle object and the genuine Rust object against a controlled LRU/percpu
 * environment.  Validation-only tooling: neither the harness nor the copied
 * renamed objects participates in the kernel build.
 */
#define _GNU_SOURCE
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stddef.h>

#define MAX_EVENTS 260000
#define MAX_VALUES 420000
#define MAX_FOLIOS 96
#define PAGE_SIZE_C 4096UL

#define PG_LOCKED_C 0
#define PG_WRITEBACK_C 1
#define PG_REFERENCED_C 2
#define PG_DIRTY_C 4
#define PG_LRU_C 5
#define PG_HEAD_C 6
#define PG_ACTIVE_C 8
#define PG_PRIVATE_C 14
#define PG_RECLAIM_C 16
#define PG_SWAPBACKED_C 17
#define PG_UNEVICTABLE_C 18
#define PG_DROPBEHIND_C 19
#define PG_MLOCKED_C 20

#define FB_LRU_ADD 0x000
#define FB_DEACTIVATE_FILE 0x100
#define FB_DEACTIVATE 0x200
#define FB_LAZYFREE 0x300
#define FB_ACTIVATE 0x400
#define FB_MOVE_TAIL 0x500
#define NR_FBATCHES 6
#define CPU_FBATCHES_BYTES 1536
#define CPU_PERCPU_BYTES 0x620
#define WORK_BYTES 32

static const uint32_t fb_offsets[NR_FBATCHES] = {
    FB_LRU_ADD, FB_DEACTIVATE_FILE, FB_DEACTIVATE,
    FB_LAZYFREE, FB_ACTIVATE, FB_MOVE_TAIL,
};

/* Byte-wise memory access avoids libc vectorization around kernel machine
 * code and makes layout dependencies explicit. */
static void hz(void *dst, size_t n)
{
    volatile unsigned char *d = dst;
    for (size_t i = 0; i < n; i++)
        d[i] = 0;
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
static void wrptr(void *base, size_t off, const void *v)
{
    wr64(base, off, (uint64_t)(uintptr_t)v);
}

/* ---- harness-controlled architecture/kernel environment ---------------- */

uint64_t const_current_task;
uint64_t __preempt_count;
uint64_t this_cpu_off;
int cpu_number;
uint64_t __per_cpu_offset[2];
uint64_t __cpu_online_mask;
void *mm_percpu_wq;
unsigned char contig_page_data[8192] __attribute__((aligned(64)));

enum event_code {
    EV_MOD_NODE = 1,
    EV_MOD_ZONE = 2,
    EV_RAW_LOCK = 3,
    EV_RAW_UNLOCK = 4,
    EV_LIST_ADD_VALID = 5,
    EV_LIST_DEL_VALID = 6,
    EV_FOLIO_MAPPING = 7,
    EV_FREE_UNREF = 8,
    EV_FREE_UNREF_ENTRY = 9,
    EV_FREE_FROZEN = 10,
    EV_MLOCK_DRAIN = 11,
    EV_MLOCK_NEW = 12,
    EV_NEED_MLOCK = 13,
    EV_WORKINGSET = 14,
    EV_MUTEX_LOCK = 15,
    EV_MUTEX_UNLOCK = 16,
    EV_QUEUE_WORK = 17,
    EV_FLUSH_WORK = 18,
    EV_SYNC_RCU = 19,
    EV_DRAIN_LOCAL = 20,
    EV_PREEMPT_THUNK = 21,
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
    uint32_t n = event_count++;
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
    if (out->nr_values < MAX_VALUES)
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

static void compare_results(const struct result *a, const struct result *b, const char *name)
{
    uint32_t n = a->nr_values < b->nr_values ? a->nr_values : b->nr_values;
    bool same = a->nr_values == b->nr_values && a->overflow == b->overflow;
    checks++;
    for (uint32_t i = 0; i < n; i++) {
        checks++;
        if (a->values[i] != b->values[i]) {
            same = false;
            fprintf(stderr, "%s first mismatch at %u: oracle=%lld rust=%lld\n",
                    name, i, (long long)a->values[i], (long long)b->values[i]);
            for (uint32_t j = i > 20 ? i - 20 : 0;
                 j < i + 12 && j < a->nr_values && j < b->nr_values; j++)
                fprintf(stderr, "  [%u] o=%lld r=%lld\n", j,
                        (long long)a->values[j], (long long)b->values[j]);
            break;
        }
    }
    if (!same) {
        failures++;
        fprintf(stderr, "DIFF FAIL: %s counts %u/%u overflow %u/%u\n",
                name, a->nr_values, b->nr_values, a->overflow, b->overflow);
    }
}

/* ---- controlled storage -------------------------------------------------- */

static unsigned char mapping_storage[256] __attribute__((aligned(64)));
static unsigned char vma_storage[256] __attribute__((aligned(64)));
static unsigned char folio_pool[MAX_FOLIOS][256] __attribute__((aligned(16)));
static bool folio_used[MAX_FOLIOS];
static unsigned char percpu_cpu1_section[CPU_PERCPU_BYTES] __attribute__((aligned(32)));
static unsigned char batch_storage[256] __attribute__((aligned(8)));
static unsigned int refs_storage[31];
static uint64_t encoded_storage[80];
static int drained_storage;
static int need_mlock_cpu_script = -1;
static uint64_t raw_flags_script = 0x200;
static uint64_t workqueue_cookie;
static uint32_t *current_gen_model;
static bool bump_gen_on_mlock;
static uint64_t scenario_values[2048];
static uint32_t scenario_value_count;

static void scenario_log(uint64_t v)
{
    if (scenario_value_count < sizeof(scenario_values) / sizeof(scenario_values[0]))
        scenario_values[scenario_value_count++] = v;
}

/* Object implementation-local storage.  The copied oracle's corresponding
 * objects were renamed before link; the Rust objects keep original names. */
extern unsigned char cpu_fbatches[CPU_FBATCHES_BYTES];
extern unsigned char oracle_cpu_fbatches[CPU_FBATCHES_BYTES];
extern unsigned char lru_add_drain_work[WORK_BYTES];
extern unsigned char oracle_lru_add_drain_work[WORK_BYTES];
extern uint64_t has_work_rust __asm__("has_work.0");
extern uint64_t oracle_has_work __asm__("oracle_has_work.0");
extern unsigned char drain_mutex_rust[24] __asm__("lock.1");
extern unsigned char oracle_drain_mutex[24] __asm__("oracle_lock.1");
extern uint32_t drain_gen_rust __asm__("lru_drain_gen.2");
extern uint32_t oracle_drain_gen __asm__("oracle_lru_drain_gen.2");
extern int lru_disable_count;
extern int oracle_lru_disable_count;

/* ---- extern models -------------------------------------------------------- */

void mod_node_page_state(void *pgdat, unsigned int item, long val)
{
    (void)pgdat;
    record_event(EV_MOD_NODE, item, (uint64_t)val, 0);
}

void __mod_zone_page_state(void *zone, unsigned int item, long val)
{
    uint64_t zid = ((unsigned char *)zone - contig_page_data) / 0x4c0;
    record_event(EV_MOD_ZONE, zid, item, (uint64_t)val);
}

unsigned long _raw_spin_lock_irqsave(void *lock)
{
    record_event(EV_RAW_LOCK, (uint64_t)(uintptr_t)lock, 0, 0);
    return (unsigned long)raw_flags_script;
}

void _raw_spin_unlock_irqrestore(void *lock, unsigned long flags)
{
    record_event(EV_RAW_UNLOCK, (uint64_t)(uintptr_t)lock, flags, 0);
}

bool __list_add_valid_or_report(void *new, void *prev, void *next)
{
    record_event(EV_LIST_ADD_VALID, (uint64_t)(uintptr_t)new,
                 (uint64_t)(uintptr_t)prev, (uint64_t)(uintptr_t)next);
    return true;
}

bool __list_del_entry_valid_or_report(void *entry)
{
    record_event(EV_LIST_DEL_VALID, (uint64_t)(uintptr_t)entry, 0, 0);
    return true;
}

void *folio_mapping(const void *folio)
{
    uint64_t mapping = rd64(folio, 0x18);
    void *ret = (mapping & 3) ? NULL : (void *)(uintptr_t)mapping;
    /* Slab/swap special cases are outside the valid test inputs; swapcache is
     * constant-false in the validated kernel configuration. */
    record_event(EV_FOLIO_MAPPING, (uint64_t)(uintptr_t)folio,
                 mapping, (uint64_t)(uintptr_t)ret);
    return ret;
}

void free_unref_folios(void *fbatch)
{
    uint32_t nr = *(volatile uint8_t *)fbatch;
    record_event(EV_FREE_UNREF, nr, 0, 0);
    for (uint32_t i = 0; i < nr && i < 31; i++) {
        void *folio = (void *)(uintptr_t)rd64(fbatch, 8 + i * 8);
        record_event(EV_FREE_UNREF_ENTRY, (uint64_t)(uintptr_t)folio,
                     folio ? rd64(folio, 0) : 0,
                     folio ? rd32(folio, 0x34) : 0);
    }
    /* The real allocator tail-calls folio_batch_reinit(folios) after batch
     * freeing.  Model that externally visible contract; release_pages()
     * depends on it when refilling a full batch. */
    *(volatile uint8_t *)fbatch = 0;
    *(volatile uint8_t *)((unsigned char *)fbatch + 1) = 0;
}

void free_frozen_pages(void *page, unsigned int order)
{
    record_event(EV_FREE_FROZEN, (uint64_t)(uintptr_t)page, order,
                 rd64(page, 0));
}

void mlock_drain_local(void)
{
    record_event(EV_MLOCK_DRAIN, 0, 0, 0);
    if (bump_gen_on_mlock && current_gen_model) {
        (*current_gen_model)++;
        bump_gen_on_mlock = false;
    }
}

void mlock_new_folio(void *folio)
{
    record_event(EV_MLOCK_NEW, (uint64_t)(uintptr_t)folio, rd64(folio, 0), 0);
}

bool need_mlock_drain(int cpu)
{
    bool ret = need_mlock_cpu_script == cpu;
    record_event(EV_NEED_MLOCK, (uint32_t)cpu, ret, 0);
    return ret;
}

void workingset_activation(void *folio)
{
    record_event(EV_WORKINGSET, (uint64_t)(uintptr_t)folio, rd64(folio, 0), 0);
}

void mutex_lock(void *lock)
{
    (void)lock;
    record_event(EV_MUTEX_LOCK, 1, 0, 0);
    wr64(lock, 0, 1);
}

void mutex_unlock(void *lock)
{
    (void)lock;
    record_event(EV_MUTEX_UNLOCK, 1, 0, 0);
    wr64(lock, 0, 0);
}

bool queue_work_on(int cpu, void *wq, void *work)
{
    uint64_t data = rd64(work, 0);
    uint64_t func = rd64(work, 0x18);
    (void)wq;
    record_event(EV_QUEUE_WORK, (uint32_t)cpu, data, func != 0);
    if (func) {
        void (*fn)(void *) = (void (*)(void *))(uintptr_t)func;
        int old_cpu = cpu_number;
        uint64_t old_off = this_cpu_off;
        cpu_number = cpu;
        this_cpu_off = __per_cpu_offset[cpu & 1];
        fn(work);
        cpu_number = old_cpu;
        this_cpu_off = old_off;
    }
    return true;
}

bool flush_work(void *work)
{
    record_event(EV_FLUSH_WORK, rd64(work, 0), rd64(work, 0x18) != 0, 0);
    return true;
}

void synchronize_rcu_expedited(void)
{
    record_event(EV_SYNC_RCU, 0, 0, 0);
}

void drain_local_pages(void *zone)
{
    uint64_t zid = ((unsigned char *)zone - contig_page_data) / 0x4c0;
    record_event(EV_DRAIN_LOCAL, zid, (uint64_t)(uintptr_t)zone, 0);
}

static void __attribute__((used)) preempt_schedule_thunk_c(void)
{
    record_event(EV_PREEMPT_THUNK, 0, 0, 0);
}

/* The real x86 preempt thunk preserves all caller-saved registers.  Model
 * that nonstandard ABI explicitly; an ordinary C stub would be incorrect. */
__asm__(
".globl preempt_schedule_thunk\n"
".type preempt_schedule_thunk,@function\n"
"preempt_schedule_thunk:\n"
"\tpushq %rax\n"
"\tpushq %rcx\n"
"\tpushq %rdx\n"
"\tpushq %rsi\n"
"\tpushq %rdi\n"
"\tpushq %r8\n"
"\tpushq %r9\n"
"\tpushq %r10\n"
"\tpushq %r11\n"
"\tcall preempt_schedule_thunk_c\n"
"\tpopq %r11\n"
"\tpopq %r10\n"
"\tpopq %r9\n"
"\tpopq %r8\n"
"\tpopq %rdi\n"
"\tpopq %rsi\n"
"\tpopq %rdx\n"
"\tpopq %rcx\n"
"\tpopq %rax\n"
"\tret\n"
".size preempt_schedule_thunk,.-preempt_schedule_thunk\n");

/* ---- implementation surface ---------------------------------------------- */

struct implementation {
    const char *name;
    unsigned char *fbatches;
    unsigned char *work0;
    uint64_t *has_work;
    unsigned char *mutex;
    uint32_t *gen;
    int *lru_disable;
    void (*deactivate_file_folio)(void *);
    void (*folio_activate)(void *);
    void (*folio_add_lru)(void *);
    void (*folio_add_lru_vma)(void *, void *);
    void (*__folio_batch_release)(void *);
    void (*folio_batch_remove_exceptionals)(void *);
    void (*folio_deactivate)(void *);
    void (*folio_mark_accessed)(void *);
    void (*folio_mark_lazyfree)(void *);
    void (*__folio_put)(void *);
    void (*folio_rotate_reclaimable)(void *);
    void (*folios_put_refs)(void *, unsigned int *);
    void (*lru_add_drain)(void);
    void (*lru_add_drain_all)(void);
    void (*lru_add_drain_cpu)(int);
    void (*lru_add_drain_cpu_zone)(void *);
    void (*lru_cache_disable)(void);
    void (*lru_cache_drain_for_folio)(const void *, unsigned int, int *);
    void (*release_pages)(void *, int);
    unsigned int (*folio_order)(const void *);
    uint64_t (*folio_nr_pages)(const void *);
    int (*folio_expected_ref_count)(const void *);
};

extern void oracle_deactivate_file_folio(void *);
extern void oracle_folio_activate(void *);
extern void oracle_folio_add_lru(void *);
extern void oracle_folio_add_lru_vma(void *, void *);
extern void oracle___folio_batch_release(void *);
extern void oracle_folio_batch_remove_exceptionals(void *);
extern void oracle_folio_deactivate(void *);
extern void oracle_folio_mark_accessed(void *);
extern void oracle_folio_mark_lazyfree(void *);
extern void oracle___folio_put(void *);
extern void oracle_folio_rotate_reclaimable(void *);
extern void oracle_folios_put_refs(void *, unsigned int *);
extern void oracle_lru_add_drain(void);
extern void oracle_lru_add_drain_all(void);
extern void oracle_lru_add_drain_cpu(int);
extern void oracle_lru_add_drain_cpu_zone(void *);
extern void oracle_lru_cache_disable(void);
extern void oracle_lru_cache_drain_for_folio(const void *, unsigned int, int *);
extern void oracle_release_pages(void *, int);
extern unsigned int oracle_folio_order(const void *);
extern uint64_t oracle_folio_nr_pages(const void *);
extern int oracle_folio_expected_ref_count(const void *);

extern void deactivate_file_folio(void *);
extern void folio_activate(void *);
extern void folio_add_lru(void *);
extern void folio_add_lru_vma(void *, void *);
extern void __folio_batch_release(void *);
extern void folio_batch_remove_exceptionals(void *);
extern void folio_deactivate(void *);
extern void folio_mark_accessed(void *);
extern void folio_mark_lazyfree(void *);
extern void __folio_put(void *);
extern void folio_rotate_reclaimable(void *);
extern void folios_put_refs(void *, unsigned int *);
extern void lru_add_drain(void);
extern void lru_add_drain_all(void);
extern void lru_add_drain_cpu(int);
extern void lru_add_drain_cpu_zone(void *);
extern void lru_cache_disable(void);
extern void lru_cache_drain_for_folio(const void *, unsigned int, int *);
extern void release_pages(void *, int);
extern unsigned int folio_order(const void *);
extern uint64_t folio_nr_pages(const void *);
extern int folio_expected_ref_count(const void *);

static const struct implementation impl_oracle = {
    "oracle", oracle_cpu_fbatches, oracle_lru_add_drain_work,
    &oracle_has_work, oracle_drain_mutex, &oracle_drain_gen, &oracle_lru_disable_count,
    oracle_deactivate_file_folio, oracle_folio_activate, oracle_folio_add_lru,
    oracle_folio_add_lru_vma, oracle___folio_batch_release,
    oracle_folio_batch_remove_exceptionals, oracle_folio_deactivate,
    oracle_folio_mark_accessed, oracle_folio_mark_lazyfree, oracle___folio_put,
    oracle_folio_rotate_reclaimable, oracle_folios_put_refs, oracle_lru_add_drain,
    oracle_lru_add_drain_all, oracle_lru_add_drain_cpu, oracle_lru_add_drain_cpu_zone,
    oracle_lru_cache_disable, oracle_lru_cache_drain_for_folio, oracle_release_pages,
    oracle_folio_order, oracle_folio_nr_pages, oracle_folio_expected_ref_count,
};

static const struct implementation impl_rust = {
    "rust", cpu_fbatches, lru_add_drain_work,
    &has_work_rust, drain_mutex_rust, &drain_gen_rust, &lru_disable_count,
    deactivate_file_folio, folio_activate, folio_add_lru,
    folio_add_lru_vma, __folio_batch_release,
    folio_batch_remove_exceptionals, folio_deactivate,
    folio_mark_accessed, folio_mark_lazyfree, __folio_put,
    folio_rotate_reclaimable, folios_put_refs, lru_add_drain,
    lru_add_drain_all, lru_add_drain_cpu, lru_add_drain_cpu_zone,
    lru_cache_disable, lru_cache_drain_for_folio, release_pages,
    folio_order, folio_nr_pages, folio_expected_ref_count,
};

/* ---- object/model setup and capture --------------------------------------- */

static void init_list_head_at(void *head)
{
    wrptr(head, 0, head);
    wrptr(head, 8, head);
}

static void init_lru_heads(void)
{
    unsigned char *lruvec = contig_page_data + 0xf80;
    for (int i = 0; i < 5; i++)
        init_list_head_at(lruvec + i * 16);
}

static void reset_case(void)
{
    hz(mapping_storage, sizeof(mapping_storage));
    hz(vma_storage, sizeof(vma_storage));
    hz(folio_pool, sizeof(folio_pool));
    hz(folio_used, sizeof(folio_used));
    hz(percpu_cpu1_section, sizeof(percpu_cpu1_section));
    hz(batch_storage, sizeof(batch_storage));
    hz(refs_storage, sizeof(refs_storage));
    hz(encoded_storage, sizeof(encoded_storage));
    hz(contig_page_data, sizeof(contig_page_data));
    hz(cpu_fbatches, CPU_FBATCHES_BYTES);
    hz(oracle_cpu_fbatches, CPU_FBATCHES_BYTES);
    hz(lru_add_drain_work, WORK_BYTES);
    hz(oracle_lru_add_drain_work, WORK_BYTES);
    hz(drain_mutex_rust, 24);
    hz(oracle_drain_mutex, 24);
    has_work_rust = 0;
    oracle_has_work = 0;
    drain_gen_rust = 0;
    oracle_drain_gen = 0;
    lru_disable_count = 0;
    oracle_lru_disable_count = 0;
    drained_storage = 0;
    need_mlock_cpu_script = -1;
    raw_flags_script = 0x200;
    bump_gen_on_mlock = false;
    scenario_value_count = 0;
    hz(scenario_values, sizeof(scenario_values));
    event_count = 0;
    event_overflow = 0;
    __preempt_count = 2;
    this_cpu_off = 0;
    cpu_number = 0;
    __cpu_online_mask = 3;
    __per_cpu_offset[0] = 0;
    __per_cpu_offset[1] = 0;
    mm_percpu_wq = &workqueue_cookie;
    init_lru_heads();
}

static void prepare_impl(const struct implementation *impl)
{
    __per_cpu_offset[0] = 0;
    __per_cpu_offset[1] = (uint64_t)(uintptr_t)(percpu_cpu1_section + 0x20) -
                          (uint64_t)(uintptr_t)impl->fbatches;
    this_cpu_off = 0;
    cpu_number = 0;
    current_gen_model = impl->gen;
}

static void *make_folio(unsigned int slot, uint64_t flags, uint8_t order,
                        uint32_t refcount, int32_t mapcount, uint64_t mapping)
{
    require_true(slot < MAX_FOLIOS, "folio slot capacity");
    folio_used[slot] = true;
    hz(folio_pool[slot], sizeof(folio_pool[slot]));
    wr64(folio_pool[slot], 0, flags);
    wr64(folio_pool[slot], 0x18, mapping);
    wr32(folio_pool[slot], 0x30, (uint32_t)mapcount);
    wr32(folio_pool[slot], 0x34, refcount);
    folio_pool[slot][0x40] = order;
    wr32(folio_pool[slot], 0x50, 0xffffffffU);
    return folio_pool[slot];
}

static void batch_set_count(void *base, uint32_t off, uint8_t nr)
{
    *(volatile uint8_t *)((unsigned char *)base + off) = nr;
}

static void batch_put_entry(void *base, uint32_t off, uint8_t idx, void *folio)
{
    wrptr((unsigned char *)base + off, 8 + (size_t)idx * 8, folio);
}

static void insert_lru_tail(void *folio, int lru)
{
    unsigned char *head = contig_page_data + 0xf80 + (uint32_t)lru * 16;
    unsigned char *entry = (unsigned char *)folio + 8;
    uint64_t prev = rd64(head, 8);
    wrptr(entry, 0, head);
    wr64(entry, 8, prev);
    wrptr((void *)(uintptr_t)prev, 0, entry);
    wrptr(head, 8, entry);
}

static void capture_batch_memory(struct result *out, const unsigned char *base)
{
    for (int b = 0; b < NR_FBATCHES; b++) {
        const unsigned char *fb = base + fb_offsets[b];
        uint32_t nr = fb[0];
        putv(out, nr);
        putv(out, fb[1]);
        putv(out, fb[2]);
        if (nr > 31)
            nr = 31;
        for (uint32_t i = 0; i < nr; i++)
            putv(out, (int64_t)rd64(fb, 8 + i * 8));
    }
}

static void capture_lists(struct result *out)
{
    unsigned char *lruvec = contig_page_data + 0xf80;
    for (int l = 0; l < 5; l++) {
        unsigned char *head = lruvec + l * 16;
        putv(out, (int64_t)rd64(head, 0));
        putv(out, (int64_t)rd64(head, 8));
        uint64_t pos = rd64(head, 0);
        uint32_t count = 0;
        int64_t seq[40];
        while (pos != (uint64_t)(uintptr_t)head && count < 31) {
            seq[count++] = (int64_t)(pos - 8);
            pos = rd64((void *)(uintptr_t)pos, 0);
        }
        putv(out, count);
        for (uint32_t i = 0; i < count; i++)
            putv(out, seq[i]);
    }
}

static void capture_work(struct result *out, const unsigned char *work)
{
    putv(out, (int64_t)rd64(work, 0));
    putv(out, rd64(work, 8) == (uint64_t)(uintptr_t)(work + 8));
    putv(out, rd64(work, 0x10) == (uint64_t)(uintptr_t)(work + 8));
    putv(out, rd64(work, 0x18) != 0);
}

static void capture_events(struct result *out)
{
    putv(out, event_count);
    putv(out, event_overflow);
    uint32_t n = event_count < MAX_EVENTS ? event_count : MAX_EVENTS;
    for (uint32_t i = 0; i < n; i++) {
        putv(out, events[i].code);
        putv(out, (int64_t)events[i].a);
        putv(out, (int64_t)events[i].b);
        putv(out, (int64_t)events[i].c);
    }
}

static void capture_all(struct result *out, const struct implementation *impl)
{
    putv(out, (int64_t)__preempt_count);
    putv(out, *impl->lru_disable);
    putv(out, (int64_t)*impl->gen);
    putv(out, (int64_t)*impl->has_work);
    putv(out, (int64_t)rd64(impl->mutex, 0));

    capture_batch_memory(out, impl->fbatches);
    capture_batch_memory(out, percpu_cpu1_section + 0x20);
    capture_work(out, impl->work0);
    capture_work(out, percpu_cpu1_section);
    capture_lists(out);

    putv(out, batch_storage[0]);
    putv(out, batch_storage[1]);
    putv(out, batch_storage[2]);
    for (uint32_t i = 0; i < 8; i++)
        putv(out, (int64_t)rd64(batch_storage, 8 + i * 8));
    putv(out, drained_storage);

    uint32_t used = 0;
    for (uint32_t i = 0; i < MAX_FOLIOS; i++)
        if (folio_used[i])
            used++;
    putv(out, used);
    for (uint32_t i = 0; i < MAX_FOLIOS; i++) {
        if (!folio_used[i])
            continue;
        putv(out, i);
        putv(out, (int64_t)rd64(folio_pool[i], 0));
        putv(out, (int64_t)rd64(folio_pool[i], 8));
        putv(out, (int64_t)rd64(folio_pool[i], 0x10));
        putv(out, (int64_t)rd64(folio_pool[i], 0x18));
        putv(out, (int64_t)rd64(folio_pool[i], 0x20));
        putv(out, (int64_t)rd64(folio_pool[i], 0x28));
        putv(out, rd32(folio_pool[i], 0x30));
        putv(out, rd32(folio_pool[i], 0x34));
        putv(out, folio_pool[i][0x40]);
        putv(out, rd32(folio_pool[i], 0x50));
    }
    putv(out, scenario_value_count);
    for (uint32_t i = 0; i < scenario_value_count; i++)
        putv(out, (int64_t)scenario_values[i]);
    capture_events(out);
}

/* ---- differential cases ---------------------------------------------------- */

static void case_add_file_small(const struct implementation *impl)
{
    void *f = make_folio(1, 1ULL << 62, 0, 1, -1, (uint64_t)(uintptr_t)mapping_storage);
    impl->folio_add_lru(f);
    impl->lru_add_drain();
}

static void case_add_large_immediate(const struct implementation *impl)
{
    void *f = make_folio(2, (2ULL << 62) | (1ULL << PG_HEAD_C), 1, 1, -1,
                         (uint64_t)(uintptr_t)mapping_storage);
    impl->folio_add_lru(f);
}

static void case_add_unevictable(const struct implementation *impl)
{
    wr64(mapping_storage, 0x68, 1ULL << 3);
    void *f = make_folio(3, 0, 0, 1, -1, (uint64_t)(uintptr_t)mapping_storage);
    impl->folio_add_lru(f);
    impl->lru_add_drain();
}

static void case_batch_full(const struct implementation *impl)
{
    for (uint32_t i = 0; i < 31; i++) {
        void *f = make_folio(i, 0, 0, 1, -1, (uint64_t)(uintptr_t)mapping_storage);
        impl->folio_add_lru(f);
    }
}

static void case_mark_accessed_matrix(const struct implementation *impl)
{
    void *drop = make_folio(1, 1ULL << PG_DROPBEHIND_C, 0, 1, -1, 0);
    void *first = make_folio(2, 0, 0, 1, -1, 0);
    void *active = make_folio(3, (1ULL << PG_REFERENCED_C) | (1ULL << PG_ACTIVE_C), 0, 1, -1, 0);
    void *unev = make_folio(4, (1ULL << PG_REFERENCED_C) | (1ULL << PG_UNEVICTABLE_C), 0, 1, -1, 0);
    void *inact = make_folio(5, (1ULL << PG_REFERENCED_C) | (1ULL << PG_LRU_C), 0, 2, -1,
                             (uint64_t)(uintptr_t)mapping_storage);
    insert_lru_tail(inact, 2);
    impl->folio_mark_accessed(drop);
    impl->folio_mark_accessed(first);
    impl->folio_mark_accessed(active);
    impl->folio_mark_accessed(unev);
    impl->folio_mark_accessed(inact);
    impl->lru_add_drain();
}

static void case_rotate_move_tail(const struct implementation *impl)
{
    void *f = make_folio(6, (1ULL << PG_LRU_C) | (1ULL << PG_RECLAIM_C), 0, 2, -1,
                         (uint64_t)(uintptr_t)mapping_storage);
    insert_lru_tail(f, 2);
    impl->folio_rotate_reclaimable(f);
    impl->lru_add_drain();
}

static void case_deactivate_variants(const struct implementation *impl)
{
    void *clean = make_folio(7, (1ULL << PG_LRU_C) | (1ULL << PG_ACTIVE_C), 0, 2, -1,
                             (uint64_t)(uintptr_t)mapping_storage);
    void *dirty = make_folio(8, (1ULL << PG_LRU_C) | (1ULL << PG_ACTIVE_C) |
                             (1ULL << PG_DIRTY_C), 0, 2, -1,
                             (uint64_t)(uintptr_t)mapping_storage);
    void *mapped = make_folio(9, (1ULL << PG_LRU_C) | (1ULL << PG_ACTIVE_C), 0, 2, 0,
                              (uint64_t)(uintptr_t)mapping_storage);
    void *writeback = make_folio(12, (1ULL << PG_LRU_C) | (1ULL << PG_ACTIVE_C) |
                                 (1ULL << PG_WRITEBACK_C), 0, 2, -1,
                                 (uint64_t)(uintptr_t)mapping_storage);
    insert_lru_tail(clean, 3);
    insert_lru_tail(dirty, 3);
    insert_lru_tail(mapped, 3);
    insert_lru_tail(writeback, 3);
    impl->deactivate_file_folio(clean);
    impl->deactivate_file_folio(dirty);
    impl->deactivate_file_folio(mapped);
    impl->deactivate_file_folio(writeback);
    impl->lru_add_drain();
}

static void case_deactivate_lazyfree(const struct implementation *impl)
{
    void *anon = make_folio(10, (1ULL << PG_LRU_C) | (1ULL << PG_ACTIVE_C) |
                            (1ULL << PG_SWAPBACKED_C), 0, 2, -1, 1);
    void *lazy = make_folio(11, (1ULL << PG_LRU_C) | (1ULL << PG_ACTIVE_C) |
                            (1ULL << PG_SWAPBACKED_C), 0, 2, -1, 1);
    insert_lru_tail(anon, 1);
    insert_lru_tail(lazy, 1);
    impl->folio_deactivate(anon);
    impl->folio_mark_lazyfree(lazy);
    impl->lru_add_drain();
}

static void case_prepopulated_drain_order(const struct implementation *impl)
{
    void *add = make_folio(1, 0, 0, 2, -1, (uint64_t)(uintptr_t)mapping_storage);
    void *tail = make_folio(2, 1ULL << PG_LRU_C, 0, 2, -1,
                            (uint64_t)(uintptr_t)mapping_storage);
    void *defile = make_folio(3, (1ULL << PG_LRU_C) | (1ULL << PG_ACTIVE_C), 0, 2, -1,
                              (uint64_t)(uintptr_t)mapping_storage);
    void *deact = make_folio(4, (1ULL << PG_LRU_C) | (1ULL << PG_ACTIVE_C) |
                             (1ULL << PG_SWAPBACKED_C), 0, 2, -1, 1);
    void *lazy = make_folio(5, (1ULL << PG_LRU_C) | (1ULL << PG_SWAPBACKED_C), 0, 2, -1, 1);
    void *act = make_folio(6, 1ULL << PG_LRU_C, 0, 2, -1,
                           (uint64_t)(uintptr_t)mapping_storage);
    insert_lru_tail(tail, 2);
    insert_lru_tail(defile, 3);
    insert_lru_tail(deact, 1);
    insert_lru_tail(lazy, 0);
    insert_lru_tail(act, 2);

    batch_put_entry(impl->fbatches, FB_LRU_ADD, 0, add);
    batch_set_count(impl->fbatches, FB_LRU_ADD, 1);
    batch_put_entry(impl->fbatches, FB_MOVE_TAIL, 0, tail);
    batch_set_count(impl->fbatches, FB_MOVE_TAIL, 1);
    batch_put_entry(impl->fbatches, FB_DEACTIVATE_FILE, 0, defile);
    batch_set_count(impl->fbatches, FB_DEACTIVATE_FILE, 1);
    batch_put_entry(impl->fbatches, FB_DEACTIVATE, 0, deact);
    batch_set_count(impl->fbatches, FB_DEACTIVATE, 1);
    batch_put_entry(impl->fbatches, FB_LAZYFREE, 0, lazy);
    batch_set_count(impl->fbatches, FB_LAZYFREE, 1);
    batch_put_entry(impl->fbatches, FB_ACTIVATE, 0, act);
    batch_set_count(impl->fbatches, FB_ACTIVATE, 1);
    impl->lru_add_drain();
}

static void case_folios_put_refs_matrix(const struct implementation *impl)
{
    void * survivor = make_folio(1, 0, 0, 2, -1, 0);
    void *free_plain = make_folio(2, 0, 0, 1, -1, 0);
    void *free_two = make_folio(3, 0, 0, 3, -1, 0);
    void *free_lru = make_folio(4, 1ULL << PG_LRU_C, 0, 1, -1,
                                (uint64_t)(uintptr_t)mapping_storage);
    insert_lru_tail(free_lru, 2);

    hz(batch_storage, sizeof(batch_storage));
    batch_storage[0] = 5;
    wrptr(batch_storage, 8, NULL);
    wrptr(batch_storage, 0x10, survivor);
    wrptr(batch_storage, 0x18, free_plain);
    wrptr(batch_storage, 0x20, free_two);
    wrptr(batch_storage, 0x28, free_lru);
    refs_storage[0] = 1;
    refs_storage[1] = 1;
    refs_storage[2] = 1;
    refs_storage[3] = 2;
    refs_storage[4] = 1;
    impl->folios_put_refs(batch_storage, refs_storage);
}

static void case_release_encoded(const struct implementation *impl)
{
    void *a = make_folio(1, 0, 0, 2, -1, 0);
    void *b = make_folio(2, 0, 0, 1, -1, 0);
    void *head = make_folio(3, 1ULL << PG_HEAD_C, 1, 1, -1, 0);
    void *tailpage = make_folio(4, 0, 0, 1, -1, 0);
    wr64(tailpage, 8, (uint64_t)(uintptr_t)head + 1);
    encoded_storage[0] = (uint64_t)(uintptr_t)a | 2;
    encoded_storage[1] = 2UL << 2;
    encoded_storage[2] = (uint64_t)(uintptr_t)b;
    encoded_storage[3] = (uint64_t)(uintptr_t)tailpage;
    impl->release_pages(encoded_storage, 4);
}

static void case_folio_put_lru(const struct implementation *impl)
{
    void *f = make_folio(1, 1ULL << PG_LRU_C, 0, 0, -1,
                         (uint64_t)(uintptr_t)mapping_storage);
    insert_lru_tail(f, 2);
    impl->__folio_put(f);
}

static void case_folio_put_large(const struct implementation *impl)
{
    void *f = make_folio(1, 1ULL << PG_HEAD_C, 2, 0, -1, 0);
    impl->__folio_put(f);
}

static void case_remove_exceptionals(const struct implementation *impl)
{
    void *a = folio_pool[1];
    void *b = folio_pool[2];
    void *c = folio_pool[3];
    folio_used[1] = folio_used[2] = folio_used[3] = true;
    batch_storage[0] = 6;
    wrptr(batch_storage, 8, a);
    wr64(batch_storage, 0x10, 3);
    wrptr(batch_storage, 0x18, b);
    wr64(batch_storage, 0x20, 1);
    wrptr(batch_storage, 0x28, c);
    wr64(batch_storage, 0x30, 5);
    impl->folio_batch_remove_exceptionals(batch_storage);
}

static void case_drain_all_cpu1(const struct implementation *impl)
{
    void *lazy = make_folio(1, (1ULL << PG_LRU_C) | (1ULL << PG_SWAPBACKED_C), 0, 2, -1, 1);
    insert_lru_tail(lazy, 0);
    batch_put_entry(percpu_cpu1_section + 0x20, FB_LAZYFREE, 0, lazy);
    batch_set_count(percpu_cpu1_section + 0x20, FB_LAZYFREE, 1);
    need_mlock_cpu_script = 0;
    impl->lru_add_drain_all();
}

static void case_cache_disable(const struct implementation *impl)
{
    void *f = make_folio(1, 0, 0, 2, -1, (uint64_t)(uintptr_t)mapping_storage);
    batch_put_entry(percpu_cpu1_section + 0x20, FB_LRU_ADD, 0, f);
    batch_set_count(percpu_cpu1_section + 0x20, FB_LRU_ADD, 1);
    impl->lru_cache_disable();
}

static void case_cache_drain_for_folio(const struct implementation *impl)
{
    void *same = make_folio(1, 0, 0, 1, -1, (uint64_t)(uintptr_t)mapping_storage);
    void *extra = make_folio(2, 0, 0, 2, -1, (uint64_t)(uintptr_t)mapping_storage);
    drained_storage = 0;
    impl->lru_cache_drain_for_folio(same, 0, &drained_storage);
    impl->lru_cache_drain_for_folio(extra, 0, &drained_storage);
}

static void case_vma_select(const struct implementation *impl)
{
    void *locked = make_folio(1, 0, 0, 1, -1, 0);
    void *special = make_folio(2, 0, 0, 1, -1, 0);
    wr64(vma_storage, 0x20, 1ULL << 13);
    impl->folio_add_lru_vma(locked, vma_storage);
    wr64(vma_storage, 0x20, (1ULL << 13) | (1ULL << 10));
    impl->folio_add_lru_vma(special, vma_storage);
    impl->lru_add_drain();
}

static void case_drain_cpu_zone(const struct implementation *impl)
{
    void *f = make_folio(1, 0, 0, 2, -1, (uint64_t)(uintptr_t)mapping_storage);
    batch_put_entry(impl->fbatches, FB_LRU_ADD, 0, f);
    batch_set_count(impl->fbatches, FB_LRU_ADD, 1);
    impl->lru_add_drain_cpu_zone(contig_page_data);
}

static void case_batch_release(const struct implementation *impl)
{
    void *a = make_folio(1, 0, 0, 1, -1, 0);
    void *b = make_folio(2, 0, 0, 1, -1, 0);
    batch_storage[0] = 2;
    batch_storage[1] = 0;
    batch_storage[2] = 0;
    wrptr(batch_storage, 8, a);
    wrptr(batch_storage, 0x10, b);
    impl->__folio_batch_release(batch_storage);
}

static void case_lru_disabled_immediate(const struct implementation *impl)
{
    *impl->lru_disable = 1;
    void *f = make_folio(1, 0, 0, 1, -1, (uint64_t)(uintptr_t)mapping_storage);
    impl->folio_add_lru(f);
}

static void case_preempt_thunk(const struct implementation *impl)
{
    void *f = make_folio(1, 0, 0, 2, -1, (uint64_t)(uintptr_t)mapping_storage);
    batch_put_entry(impl->fbatches, FB_LRU_ADD, 0, f);
    batch_set_count(impl->fbatches, FB_LRU_ADD, 1);
    __preempt_count = 0;
    impl->lru_add_drain();
}


static void case_expected_refcount_matrix(const struct implementation *impl)
{
    void *plain = make_folio(1, 0, 0, 9, -1, (uint64_t)(uintptr_t)mapping_storage);
    void *priv = make_folio(2, 1ULL << PG_PRIVATE_C, 0, 9, -1,
                            (uint64_t)(uintptr_t)mapping_storage);
    void *unmapped = make_folio(3, 0, 0, 9, -1, 0);
    void *mapped = make_folio(4, 0, 0, 9, 0, 0);
    void *anon = make_folio(5, 1ULL << PG_PRIVATE_C, 0, 9, -1, 1);
    void *large = make_folio(6, (1ULL << PG_HEAD_C) | (1ULL << PG_PRIVATE_C), 2, 9, -1,
                             (uint64_t)(uintptr_t)mapping_storage);
    void *typed = make_folio(7, 0, 0, 9, -184549376, 0);
    wr32(large, 0x50, 0);
    void *all[] = { plain, priv, unmapped, mapped, anon, large, typed };
    for (uint32_t i = 0; i < sizeof(all) / sizeof(all[0]); i++) {
        scenario_log(impl->folio_order(all[i]));
        scenario_log(impl->folio_nr_pages(all[i]));
        scenario_log((uint32_t)impl->folio_expected_ref_count(all[i]));
    }
}

static void case_cache_activate_batch_scan(const struct implementation *impl)
{
    void *other0 = make_folio(1, 0, 0, 2, -1, (uint64_t)(uintptr_t)mapping_storage);
    void *target = make_folio(2, 1ULL << PG_REFERENCED_C, 0, 2, -1,
                              (uint64_t)(uintptr_t)mapping_storage);
    void *other1 = make_folio(3, 0, 0, 2, -1, (uint64_t)(uintptr_t)mapping_storage);
    void *absent = make_folio(4, 1ULL << PG_REFERENCED_C, 0, 2, -1,
                              (uint64_t)(uintptr_t)mapping_storage);
    batch_put_entry(impl->fbatches, FB_LRU_ADD, 0, other0);
    batch_put_entry(impl->fbatches, FB_LRU_ADD, 1, target);
    batch_put_entry(impl->fbatches, FB_LRU_ADD, 2, other1);
    batch_set_count(impl->fbatches, FB_LRU_ADD, 3);
    impl->folio_mark_accessed(target);
    impl->folio_mark_accessed(absent);
    impl->lru_add_drain();
}

static void case_page_cache_release_flag_matrix(const struct implementation *impl)
{
    void *neither = make_folio(1, 1ULL << PG_LRU_C, 0, 1, -1,
                               (uint64_t)(uintptr_t)mapping_storage);
    void *active = make_folio(2, (1ULL << PG_LRU_C) | (1ULL << PG_ACTIVE_C), 0, 1, -1,
                              (uint64_t)(uintptr_t)mapping_storage);
    void *unev = make_folio(3, (1ULL << PG_LRU_C) | (1ULL << PG_UNEVICTABLE_C), 0, 1, -1,
                            (uint64_t)(uintptr_t)mapping_storage);
    void *both = make_folio(4, (1ULL << PG_LRU_C) | (1ULL << PG_ACTIVE_C) |
                            (1ULL << PG_UNEVICTABLE_C), 0, 1, -1,
                            (uint64_t)(uintptr_t)mapping_storage);
    insert_lru_tail(neither, 2);
    insert_lru_tail(active, 3);
    batch_storage[0] = 4;
    wrptr(batch_storage, 8, neither);
    wrptr(batch_storage, 0x10, active);
    wrptr(batch_storage, 0x18, unev);
    wrptr(batch_storage, 0x20, both);
    impl->folios_put_refs(batch_storage, NULL);
}

static void case_dead_folio_freeze(const struct implementation *impl)
{
    void *small = make_folio(1, 0, 0, 1, -1, (uint64_t)(uintptr_t)mapping_storage);
    void *large = make_folio(2, 1ULL << PG_HEAD_C, 1, 1, -1,
                             (uint64_t)(uintptr_t)mapping_storage);
    batch_put_entry(impl->fbatches, FB_LRU_ADD, 0, small);
    batch_put_entry(impl->fbatches, FB_LRU_ADD, 1, large);
    batch_set_count(impl->fbatches, FB_LRU_ADD, 2);
    impl->lru_add_drain();
}

static void case_release_batch_boundary(const struct implementation *impl)
{
    for (uint32_t i = 0; i < 32; i++) {
        void *f = make_folio(i, 0, 0, 1, -1, 0);
        encoded_storage[i] = (uint64_t)(uintptr_t)f;
    }
    impl->release_pages(encoded_storage, 32);
}

static void case_batch_release_predrained(const struct implementation *impl)
{
    void *a = make_folio(1, 0, 0, 1, -1, 0);
    batch_storage[0] = 1;
    batch_storage[1] = 0;
    batch_storage[2] = 1;
    wrptr(batch_storage, 8, a);
    impl->__folio_batch_release(batch_storage);
}

static void case_drain_generation_fastpath(const struct implementation *impl)
{
    bump_gen_on_mlock = true;
    impl->lru_add_drain_all();
}

static void case_cache_disable_force_generation(const struct implementation *impl)
{
    bump_gen_on_mlock = true;
    impl->lru_cache_disable();
}

static void case_drain_all_online_mask(const struct implementation *impl)
{
    void *f = make_folio(1, 0, 0, 2, -1, (uint64_t)(uintptr_t)mapping_storage);
    batch_put_entry(percpu_cpu1_section + 0x20, FB_LRU_ADD, 0, f);
    batch_set_count(percpu_cpu1_section + 0x20, FB_LRU_ADD, 1);
    __cpu_online_mask = 1;
    impl->lru_add_drain_all();
}

static void case_drain_all_null_workqueue(const struct implementation *impl)
{
    mm_percpu_wq = NULL;
    impl->lru_add_drain_all();
}

static void case_cache_drain_states(const struct implementation *impl)
{
    void *f = make_folio(1, 0, 0, 2, -1, (uint64_t)(uintptr_t)mapping_storage);
    drained_storage = 2;
    impl->lru_cache_drain_for_folio(f, 0, &drained_storage);
    scenario_log((uint32_t)drained_storage);
    drained_storage = 1;
    impl->lru_cache_drain_for_folio(f, 0, &drained_storage);
    scenario_log((uint32_t)drained_storage);
    impl->lru_cache_drain_for_folio(f, 0, NULL);
}

typedef void (*case_fn)(const struct implementation *);

static void run_case(const char *name, case_fn fn)
{
    struct result oracle = {0};
    struct result rust = {0};

    reset_case();
    prepare_impl(&impl_oracle);
    fn(&impl_oracle);
    capture_all(&oracle, &impl_oracle);

    reset_case();
    prepare_impl(&impl_rust);
    fn(&impl_rust);
    capture_all(&rust, &impl_rust);

    compare_results(&oracle, &rust, name);
    printf("%s: values o=%u r=%u\n", name, oracle.nr_values, rust.nr_values);
}

int main(void)
{
    struct {
        const char *name;
        case_fn fn;
    } cases[] = {
        {"add_file_small", case_add_file_small},
        {"add_large_immediate", case_add_large_immediate},
        {"add_unevictable", case_add_unevictable},
        {"batch_full", case_batch_full},
        {"mark_accessed_matrix", case_mark_accessed_matrix},
        {"rotate_move_tail", case_rotate_move_tail},
        {"deactivate_variants", case_deactivate_variants},
        {"deactivate_lazyfree", case_deactivate_lazyfree},
        {"prepopulated_drain_order", case_prepopulated_drain_order},
        {"folios_put_refs_matrix", case_folios_put_refs_matrix},
        {"release_encoded", case_release_encoded},
        {"folio_put_lru", case_folio_put_lru},
        {"folio_put_large", case_folio_put_large},
        {"remove_exceptionals", case_remove_exceptionals},
        {"drain_all_cpu1", case_drain_all_cpu1},
        {"cache_disable", case_cache_disable},
        {"cache_drain_for_folio", case_cache_drain_for_folio},
        {"vma_select", case_vma_select},
        {"drain_cpu_zone", case_drain_cpu_zone},
        {"batch_release", case_batch_release},
        {"lru_disabled_immediate", case_lru_disabled_immediate},
        {"preempt_thunk", case_preempt_thunk},
        {"expected_refcount_matrix", case_expected_refcount_matrix},
        {"cache_activate_batch_scan", case_cache_activate_batch_scan},
        {"page_cache_release_flag_matrix", case_page_cache_release_flag_matrix},
        {"dead_folio_freeze", case_dead_folio_freeze},
        {"release_batch_boundary", case_release_batch_boundary},
        {"batch_release_predrained", case_batch_release_predrained},
        {"drain_generation_fastpath", case_drain_generation_fastpath},
        {"cache_disable_force_generation", case_cache_disable_force_generation},
        {"drain_all_online_mask", case_drain_all_online_mask},
        {"drain_all_null_workqueue", case_drain_all_null_workqueue},
        {"cache_drain_states", case_cache_drain_states},
    };

    for (size_t i = 0; i < sizeof(cases) / sizeof(cases[0]); i++)
        run_case(cases[i].name, cases[i].fn);

    printf("folio differential: checks=%llu failures=%llu\n",
           (unsigned long long)checks, (unsigned long long)failures);
    return failures ? 1 : 0;
}
