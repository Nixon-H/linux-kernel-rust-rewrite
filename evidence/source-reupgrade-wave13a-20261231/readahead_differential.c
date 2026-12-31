// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential harness for mm/readahead.  Executes the exact
 * machine code in the renamed GCC oracle object and in the genuine Rust
 * object against a controlled page-cache/allocation/address-space/syscall
 * environment.  Validation-only tooling; neither the harness nor the renamed
 * object copies participates in the kernel build.
 */
#define _GNU_SOURCE
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stddef.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>

#define PAGE_SHIFT_C 12UL
#define PAGE_SIZE_C (1UL << PAGE_SHIFT_C)
#define MAX_EVENTS 200000
#define MAX_VALUES 300000
#define MAX_FOLIOS 768
#define XA_ENTRIES 1024
#define PF_MEMALLOC_NOFS_C 0x40000U
#define ENOMEM_C 12
#define EEXIST_C 17

struct readahead_control_h {
    void *file;
    void *mapping;
    void *ra;
    uint64_t index;
    uint32_t nr_pages;
    uint32_t batch_count;
    uint8_t dropbehind;
    uint8_t workingset;
    uint8_t pad[6];
    uint64_t pflags;
};
_Static_assert(sizeof(struct readahead_control_h) == 0x38, "rac size");
_Static_assert(offsetof(struct readahead_control_h, index) == 0x18, "rac index");
_Static_assert(offsetof(struct readahead_control_h, nr_pages) == 0x20, "rac nr");
_Static_assert(offsetof(struct readahead_control_h, batch_count) == 0x24, "rac batch");
_Static_assert(offsetof(struct readahead_control_h, dropbehind) == 0x28, "rac drop");
_Static_assert(offsetof(struct readahead_control_h, workingset) == 0x29, "rac workingset");

struct file_ra_state_h {
    uint64_t start;
    uint32_t size;
    uint32_t async_size;
    uint32_t ra_pages;
    uint16_t order;
    uint16_t mmap_miss;
    int64_t prev_pos;
};
_Static_assert(sizeof(struct file_ra_state_h) == 0x20, "ra size");

/* Handwritten byte-wise memory helpers.  libc's vectorized string routines
 * are intentionally avoided around kernel objects whose code has kernel-style
 * stack-alignment assumptions. */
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
static void wr16(void *base, size_t off, uint16_t v)
{
    volatile unsigned char *p = (unsigned char *)base + off;
    p[0] = (unsigned char)v;
    p[1] = (unsigned char)(v >> 8);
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

uint64_t const_current_task;
uint64_t __preempt_count;

enum event_code {
    EV_XA_LOAD = 1,
    EV_FILEMAP_ADD = 2,
    EV_FILEMAP_REMOVE = 3,
    EV_ALLOC = 4,
    EV_FOLIO_PUT_EXT = 5,
    EV_FOLIO_UNLOCK = 6,
    EV_DOWN_READ = 7,
    EV_UP_READ = 8,
    EV_INODE_TO_BDI = 9,
    EV_PREV_MISS = 10,
    EV_NEXT_MISS = 11,
    EV_FDGET = 12,
    EV_FPUT = 13,
    EV_VFS_FADVISE = 14,
    EV_PREEMPT_THUNK = 15,
    CB_READAHEAD = 32,
    CB_READ_FOLIO = 33,
    CB_CONSUMED = 34,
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
    bool prefix_same = true;
    for (uint32_t i = 0; i < n && prefix_same; i++) {
        checks++;
        if (a->values[i] != b->values[i]) {
            prefix_same = false;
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

static uint32_t count_event_code(uint16_t code)
{
    uint32_t n = event_count < MAX_EVENTS ? event_count : MAX_EVENTS;
    uint32_t c = 0;
    for (uint32_t i = 0; i < n; i++)
        if (events[i].code == code)
            c++;
    return c;
}

/* ---- fake object storage ------------------------------------------------ */

static unsigned char task_storage[512] __attribute__((aligned(8)));
static unsigned char inode_storage[512] __attribute__((aligned(8)));
static unsigned char bdi_storage[256] __attribute__((aligned(8)));
static unsigned char mapping_storage[256] __attribute__((aligned(8)));
static unsigned char aops_storage[128] __attribute__((aligned(8)));
static unsigned char file_storage[128] __attribute__((aligned(8)));
static struct file_ra_state_h ra_storage __attribute__((aligned(8)));
static struct readahead_control_h rac_storage __attribute__((aligned(8)));
static unsigned char folio_pool[MAX_FOLIOS][256] __attribute__((aligned(16)));
static bool folio_used[MAX_FOLIOS];

struct xa_entry {
    uint64_t xa;
    uint64_t index;
    uint64_t value;
    uint8_t used;
};
static struct xa_entry xa_entries[XA_ENTRIES];
static uint32_t xa_entry_count;

static uint32_t alloc_call_count;
static uint32_t alloc_fail_at;
static bool alloc_set_workingset;
static uint32_t add_call_count;
static uint32_t add_fail_at;
static int32_t add_fail_error;
static uint32_t consume_readahead_count;
static long prev_miss_script;
static long next_miss_script;
static uint64_t fdget_script;
static int vfs_fadvise_script;

static void reset_events(void)
{
    event_count = 0;
    event_overflow = 0;
}

static void reset_case(void)
{
    hz(task_storage, sizeof(task_storage));
    hz(inode_storage, sizeof(inode_storage));
    hz(bdi_storage, sizeof(bdi_storage));
    hz(mapping_storage, sizeof(mapping_storage));
    hz(aops_storage, sizeof(aops_storage));
    hz(file_storage, sizeof(file_storage));
    hz(&ra_storage, sizeof(ra_storage));
    hz(&rac_storage, sizeof(rac_storage));
    hz(folio_pool, sizeof(folio_pool));
    hz(folio_used, sizeof(folio_used));
    hz(xa_entries, sizeof(xa_entries));
    xa_entry_count = 0;
    alloc_call_count = 0;
    alloc_fail_at = 0;
    alloc_set_workingset = false;
    add_call_count = 0;
    add_fail_at = 0;
    add_fail_error = -ENOMEM_C;
    consume_readahead_count = 0;
    prev_miss_script = 0;
    next_miss_script = 0;
    fdget_script = 0;
    vfs_fadvise_script = 0;
    reset_events();

    const_current_task = (uint64_t)(uintptr_t)task_storage;
    __preempt_count = 2;
    wr64(bdi_storage, 0x30, 32);
    wr64(bdi_storage, 0x38, 64);
    wr64(inode_storage, 0x38, 128 * 4096);
    wr16(inode_storage, 0, 0x8000);
    wr64(mapping_storage, 0, (uint64_t)(uintptr_t)inode_storage);
    wr32(mapping_storage, 0x38, 0x180d2);
    wr64(mapping_storage, 0x60, (uint64_t)(uintptr_t)aops_storage);
    wr64(file_storage, 0x10, (uint64_t)(uintptr_t)mapping_storage);
    wr64(file_storage, 0x20, (uint64_t)(uintptr_t)inode_storage);
    wr32(file_storage, 4, 1);
    ra_storage.ra_pages = 32;
    rac_storage.file = file_storage;
    rac_storage.mapping = mapping_storage;
    rac_storage.ra = &ra_storage;
}

static void capture_common(struct result *out)
{
    putv(out, (int64_t)rd32(task_storage, 0x2c));
    putv(out, (int64_t)__preempt_count);
    putv(out, (int64_t)alloc_call_count);
    putv(out, (int64_t)add_call_count);

    putv(out, (int64_t)(uintptr_t)rac_storage.file);
    putv(out, (int64_t)(uintptr_t)rac_storage.mapping);
    putv(out, (int64_t)(uintptr_t)rac_storage.ra);
    putv(out, (int64_t)rac_storage.index);
    putv(out, rac_storage.nr_pages);
    putv(out, rac_storage.batch_count);
    putv(out, rac_storage.dropbehind);
    putv(out, rac_storage.workingset);
    putv(out, (int64_t)rac_storage.pflags);

    putv(out, (int64_t)ra_storage.start);
    putv(out, ra_storage.size);
    putv(out, ra_storage.async_size);
    putv(out, ra_storage.ra_pages);
    putv(out, ra_storage.order);
    putv(out, (int64_t)ra_storage.prev_pos);

    putv(out, (int64_t)xa_entry_count);
    for (uint32_t i = 0; i < xa_entry_count; i++) {
        putv(out, (int64_t)xa_entries[i].xa);
        putv(out, (int64_t)xa_entries[i].index);
        putv(out, (int64_t)xa_entries[i].value);
        putv(out, xa_entries[i].used);
    }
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
        putv(out, (int64_t)rd64(folio_pool[i], 0x20));
        putv(out, rd32(folio_pool[i], 0x34));
        putv(out, folio_pool[i][0x40]);
    }
}

/* ---- xarray/page-cache and extern models -------------------------------- */

static struct xa_entry *xa_find(uint64_t xa, uint64_t index)
{
    for (uint32_t i = 0; i < xa_entry_count; i++)
        if (xa_entries[i].used && xa_entries[i].xa == xa && xa_entries[i].index == index)
            return &xa_entries[i];
    return NULL;
}

static void xa_insert_value(uint64_t xa, uint64_t index, uint64_t value)
{
    struct xa_entry *e = xa_find(xa, index);
    if (!e) {
        require_true(xa_entry_count < XA_ENTRIES, "xarray model capacity");
        e = &xa_entries[xa_entry_count++];
        e->xa = xa;
        e->index = index;
    }
    e->value = value;
    e->used = 1;
}

void *xa_load(void *xa, unsigned long index)
{
    struct xa_entry *e = xa_find((uint64_t)(uintptr_t)xa, index);
    void *ret = e ? (void *)(uintptr_t)e->value : NULL;
    record_event(EV_XA_LOAD, (uint64_t)(uintptr_t)xa, index, (uint64_t)(uintptr_t)ret);
    return ret;
}

void *__folio_alloc_noprof(uint32_t gfp, uint32_t order, int nid, void *nodemask)
{
    alloc_call_count++;
    record_event(EV_ALLOC, gfp, order, (uint32_t)nid);
    if (alloc_fail_at && alloc_call_count == alloc_fail_at)
        return NULL;
    for (uint32_t i = 0; i < MAX_FOLIOS; i++) {
        if (folio_used[i])
            continue;
        folio_used[i] = true;
        hz(folio_pool[i], sizeof(folio_pool[i]));
        /* Freshly allocated page-cache folios start locked with one ref. */
        wr64(folio_pool[i], 0, 1 | (alloc_set_workingset ? (1ULL << 9) : 0));
        wr32(folio_pool[i], 0x34, 1);
        (void)nodemask;
        return folio_pool[i];
    }
    require_true(false, "folio pool exhausted");
    return NULL;
}

void __folio_put(void *folio)
{
    record_event(EV_FOLIO_PUT_EXT, (uint64_t)(uintptr_t)folio,
                 rd32(folio, 0x34), rd64(folio, 0));
}

int filemap_add_folio(void *mapping, void *folio, unsigned long index, uint32_t gfp)
{
    add_call_count++;
    record_event(EV_FILEMAP_ADD, (uint64_t)(uintptr_t)folio, index, gfp);
    if (add_fail_at && add_call_count == add_fail_at)
        return add_fail_error;
    struct xa_entry *old = xa_find((uint64_t)(uintptr_t)mapping + 8, index);
    if (old && (old->value & 1) == 0)
        return -EEXIST_C;
    wr64(folio, 0x20, index);
    xa_insert_value((uint64_t)(uintptr_t)mapping + 8, index, (uint64_t)(uintptr_t)folio);
    return 0;
}

void filemap_remove_folio(void *folio)
{
    record_event(EV_FILEMAP_REMOVE, (uint64_t)(uintptr_t)folio,
                 rd64(folio, 0x20), rd32(folio, 0x34));
    for (uint32_t i = 0; i < xa_entry_count; i++) {
        if (xa_entries[i].used && xa_entries[i].value == (uint64_t)(uintptr_t)folio)
            xa_entries[i].used = 0;
    }
}

void folio_unlock(void *folio)
{
    record_event(EV_FOLIO_UNLOCK, (uint64_t)(uintptr_t)folio, rd64(folio, 0), 0);
    wr64(folio, 0, rd64(folio, 0) & ~1ULL);
}

void down_read(void *sem)
{
    record_event(EV_DOWN_READ, (uint64_t)(uintptr_t)sem, 0, 0);
}
void up_read(void *sem)
{
    record_event(EV_UP_READ, (uint64_t)(uintptr_t)sem, 0, 0);
}
void *inode_to_bdi(void *inode)
{
    record_event(EV_INODE_TO_BDI, (uint64_t)(uintptr_t)inode, 0, 0);
    return bdi_storage;
}
unsigned long page_cache_prev_miss(void *mapping, unsigned long index, unsigned long max_scan)
{
    record_event(EV_PREV_MISS, (uint64_t)(uintptr_t)mapping, index, max_scan);
    return (unsigned long)prev_miss_script;
}
unsigned long page_cache_next_miss(void *mapping, unsigned long index, unsigned long max_scan)
{
    record_event(EV_NEXT_MISS, (uint64_t)(uintptr_t)mapping, index, max_scan);
    return (unsigned long)next_miss_script;
}
unsigned long fdget(unsigned int fd)
{
    record_event(EV_FDGET, fd, fdget_script, 0);
    return fdget_script;
}
void fput(void *file)
{
    record_event(EV_FPUT, (uint64_t)(uintptr_t)file, 0, 0);
}
int vfs_fadvise(void *file, int64_t offset, int64_t len, int advice)
{
    record_event(EV_VFS_FADVISE, (uint64_t)(uintptr_t)file, (uint64_t)offset,
                 ((uint64_t)len << 8) | (uint64_t)(unsigned int)advice);
    return vfs_fadvise_script;
}
static void __attribute__((used)) preempt_schedule_thunk_c(void)
{
    record_event(EV_PREEMPT_THUNK, 0, 0, 0);
}

/* The real x86 preempt thunk preserves every caller-saved register; the
 * inline-asm call sites in page-cache code depend on that nonstandard ABI.
 * Model it explicitly rather than as an ordinary C function. */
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

/* ---- callback bindings and implementation surface ----------------------- */

struct implementation {
    const char *name;
    void (*file_ra_init)(void *, void *);
    void (*folio_put)(void *);
    void *(*ractl_alloc)(void *, uint32_t);
    void *(*readahead_folio)(void *);
    void (*read_pages)(void *);
    void (*ra_unbounded)(void *, unsigned long, unsigned long);
    void (*do_ra)(void *, unsigned long, unsigned long);
    void (*force_ra)(void *, unsigned long);
    void (*ra_order)(void *, void *);
    void (*sync_ra)(void *, unsigned long);
    void (*async_ra)(void *, void *, unsigned long);
    long (*ksys)(int, int64_t, unsigned long);
    long (*sys)(void *);
    void (*expand)(void *, int64_t, unsigned long);
};

extern void oracle_file_ra_state_init(void *, void *);
extern void oracle_folio_put(void *);
extern void *oracle_ractl_alloc_alias(void *, uint32_t) __asm__("oracle_ractl_alloc_folio.constprop.0");
extern void *oracle_readahead_folio(void *);
extern void oracle_read_pages(void *);
extern void oracle_page_cache_ra_unbounded(void *, unsigned long, unsigned long);
extern void oracle_do_page_cache_ra(void *, unsigned long, unsigned long);
extern void oracle_force_page_cache_ra(void *, unsigned long);
extern void oracle_page_cache_ra_order(void *, void *);
extern void oracle_page_cache_sync_ra(void *, unsigned long);
extern void oracle_page_cache_async_ra(void *, void *, unsigned long);
extern long oracle_ksys_readahead(int, int64_t, unsigned long);
extern long oracle___x64_sys_readahead(void *);
extern void oracle_readahead_expand(void *, int64_t, unsigned long);

extern void file_ra_state_init(void *, void *);
extern void folio_put(void *);
extern void *ractl_alloc_alias(void *, uint32_t) __asm__("ractl_alloc_folio.constprop.0");
extern void *readahead_folio(void *);
extern void read_pages(void *);
extern void page_cache_ra_unbounded(void *, unsigned long, unsigned long);
extern void do_page_cache_ra(void *, unsigned long, unsigned long);
extern void force_page_cache_ra(void *, unsigned long);
extern void page_cache_ra_order(void *, void *);
extern void page_cache_sync_ra(void *, unsigned long);
extern void page_cache_async_ra(void *, void *, unsigned long);
extern long ksys_readahead(int, int64_t, unsigned long);
extern long __x64_sys_readahead(void *);
extern void readahead_expand(void *, int64_t, unsigned long);

static const struct implementation *active_impl;

static void cb_readahead(void *ractl)
{
    struct readahead_control_h *r = ractl;
    record_event(CB_READAHEAD, r->index, r->nr_pages, r->batch_count);
    for (uint32_t i = 0; i < consume_readahead_count; i++) {
        void *folio = active_impl->readahead_folio(ractl);
        record_event(CB_CONSUMED, (uint64_t)(uintptr_t)folio,
                     r->index, r->nr_pages);
        if (!folio)
            break;
        folio_unlock(folio);
    }
}

static int cb_read_folio(void *file, void *folio)
{
    record_event(CB_READ_FOLIO, (uint64_t)(uintptr_t)file,
                 (uint64_t)(uintptr_t)folio, rd64(folio, 0x20));
    folio_unlock(folio);
    return 0;
}

static void install_aops(bool read_folio, bool readahead)
{
    wr64(aops_storage, 0, read_folio ? (uint64_t)(uintptr_t)cb_read_folio : 0);
    wr64(aops_storage, 0x18, readahead ? (uint64_t)(uintptr_t)cb_readahead : 0);
}

static void *reserve_folio(unsigned long index, uint64_t flags, uint8_t order, uint32_t refcount)
{
    for (uint32_t i = 0; i < MAX_FOLIOS; i++) {
        if (folio_used[i])
            continue;
        folio_used[i] = true;
        hz(folio_pool[i], sizeof(folio_pool[i]));
        wr64(folio_pool[i], 0, flags);
        wr64(folio_pool[i], 0x20, index);
        wr32(folio_pool[i], 0x34, refcount);
        folio_pool[i][0x40] = order;
        return folio_pool[i];
    }
    require_true(false, "reserve folio capacity");
    return NULL;
}

static void *install_cache_folio(unsigned long index, uint64_t flags, uint8_t order)
{
    void *folio = reserve_folio(index, flags, order, 1);
    xa_insert_value((uint64_t)(uintptr_t)mapping_storage + 8, index,
                    (uint64_t)(uintptr_t)folio);
    return folio;
}

static void setup_batch(unsigned long index, uint32_t nr)
{
    rac_storage.index = index;
    rac_storage.nr_pages = nr;
    rac_storage.batch_count = 0;
    for (uint32_t i = 0; i < nr; i++)
        install_cache_folio(index + i, 1, 0);
}

static void capture_case(struct result *out)
{
    capture_common(out);
    capture_events(out);
}

/* ---- direct helper/machine-edge scenarios -------------------------------- */

static void sc_helpers(const struct implementation *impl, struct result *out)
{
    /* file_ra_state_init truncates bdi->ra_pages into the u32 state field and
     * writes prev_pos=-1 without touching any other input state. */
    reset_case();
    wr64(bdi_storage, 0x30, 0x100000005ULL);
    impl->file_ra_init(&ra_storage, mapping_storage);
    require_true(ra_storage.ra_pages == 5, "file_ra_state_init truncation");
    require_true(ra_storage.prev_pos == -1, "file_ra_state_init prev_pos");
    capture_case(out);

    /* folio_put: nonzero final refcount does not call the slow extern; final
     * zero does exactly once. */
    reset_case();
    void *f = reserve_folio(0, 1, 0, 2);
    impl->folio_put(f);
    require_true(rd32(f, 0x34) == 1, "folio_put nonfinal decrement");
    require_true(count_event_code(EV_FOLIO_PUT_EXT) == 0, "folio_put nonfinal no extern");
    capture_case(out);

    reset_case();
    f = reserve_folio(0, 1, 0, 1);
    impl->folio_put(f);
    require_true(rd32(f, 0x34) == 0, "folio_put final zero");
    require_true(count_event_code(EV_FOLIO_PUT_EXT) == 1, "folio_put final extern");
    capture_case(out);

    /* ractl allocation propagates exact allocation arguments and dropbehind. */
    reset_case();
    rac_storage.dropbehind = 0;
    f = impl->ractl_alloc(&rac_storage, 0x180d2 | 0x12000);
    require_true(f != NULL, "ractl allocation success");
    require_true((rd64(f, 0) & (1ULL << 19)) == 0, "dropbehind clear without request");
    capture_case(out);

    reset_case();
    rac_storage.dropbehind = 1;
    f = impl->ractl_alloc(&rac_storage, 0x180d2 | 0x12000);
    require_true(f != NULL && (rd64(f, 0) & (1ULL << 19)) != 0,
                 "dropbehind propagated");
    capture_case(out);

    reset_case();
    alloc_fail_at = 1;
    require_true(impl->ractl_alloc(&rac_storage, 0x12000) == NULL,
                 "allocation failure return");
    capture_case(out);

    /* Empty readahead_folio is NULL and zeroes batch_count. */
    reset_case();
    rac_storage.index = 77;
    rac_storage.nr_pages = 0;
    rac_storage.batch_count = 0;
    require_true(impl->readahead_folio(&rac_storage) == NULL, "empty readahead_folio");
    require_true(rac_storage.batch_count == 0, "empty batch zero");
    capture_case(out);

    /* Partial previous batch is folded into index/count before loading the
     * next small folio; returned folio is put exactly once. */
    reset_case();
    rac_storage.index = 5;
    rac_storage.nr_pages = 3;
    rac_storage.batch_count = 1;
    f = install_cache_folio(6, 1, 0);
    void *got = impl->readahead_folio(&rac_storage);
    require_true(got == f, "small folio returned");
    require_true(rac_storage.index == 6 && rac_storage.nr_pages == 2 &&
                 rac_storage.batch_count == 1, "small batch accounting");
    capture_case(out);

    /* Large-folio order byte controls batch_count even though allocation
     * orders are compile-time zero in this configuration. */
    reset_case();
    rac_storage.index = 8;
    rac_storage.nr_pages = 20;
    rac_storage.batch_count = 2;
    f = install_cache_folio(10, 1 | (1ULL << 6), 3);
    got = impl->readahead_folio(&rac_storage);
    require_true(got == f && rac_storage.batch_count == 8,
                 "large folio batch order");
    capture_case(out);
}

/* ---- read_pages consumption paths --------------------------------------- */

static void readpages_case(const struct implementation *impl, struct result *out,
                           bool use_readahead, uint32_t consume, uint32_t nr,
                           const char *model)
{
    reset_case();
    install_aops(true, use_readahead);
    consume_readahead_count = consume;
    setup_batch(7, nr);
    impl->read_pages(&rac_storage);
    require_true(rac_storage.nr_pages == 0, model);
    capture_case(out);
}

static void sc_read_pages(const struct implementation *impl, struct result *out)
{
    active_impl = impl;

    reset_case();
    install_aops(true, true);
    rac_storage.nr_pages = 0;
    impl->read_pages(&rac_storage);
    require_true(count_event_code(CB_READAHEAD) == 0, "empty read_pages no callback");
    capture_case(out);

    readpages_case(impl, out, true, 0, 3, "readahead cleanup drains all");
    require_true(count_event_code(EV_FILEMAP_REMOVE) == 3, "cleanup removes three");

    readpages_case(impl, out, true, 2, 3, "callback consume two cleanup one");
    require_true(count_event_code(CB_CONSUMED) == 2, "two callback-consumed folios");

    readpages_case(impl, out, true, 5, 2, "callback overconsume stops at null");
    readpages_case(impl, out, false, 0, 3, "read_folio fallback drains all");
    require_true(count_event_code(CB_READ_FOLIO) == 3, "three read_folio callbacks");
}

/* ---- page_cache_ra_unbounded matrix ------------------------------------- */

static void unbounded_case(const struct implementation *impl, struct result *out,
                           unsigned long index, unsigned long nr, unsigned long lookahead)
{
    rac_storage.index = index;
    rac_storage.nr_pages = 0;
    rac_storage.batch_count = 0;
    impl->ra_unbounded(&rac_storage, nr, lookahead);
    capture_case(out);
}

static uint32_t count_marked_folios(void)
{
    uint32_t n = 0;
    for (uint32_t i = 0; i < MAX_FOLIOS; i++)
        if (folio_used[i] && (rd64(folio_pool[i], 0) & (1ULL << 16)))
            n++;
    return n;
}

static void sc_unbounded(const struct implementation *impl, struct result *out)
{
    active_impl = impl;

    /* nr=0 still performs the NOFS bracket and final read_pages call, but no
     * allocation or xarray probing. */
    reset_case();
    install_aops(true, true);
    unbounded_case(impl, out, 10, 0, 0);
    require_true(alloc_call_count == 0, "unbounded zero allocations");

    /* Lookahead positions: middle marks exactly one folio, zero/nr/greater
     * exercise the boundary predicate exactly. */
    reset_case();
    install_aops(true, true);
    unbounded_case(impl, out, 10, 4, 1);
    require_true(alloc_call_count == 4, "unbounded allocated four");
    require_true(count_marked_folios() == 1, "one readahead mark middle");

    reset_case();
    install_aops(true, true);
    unbounded_case(impl, out, 10, 4, 0);
    require_true(count_marked_folios() == 0, "lookahead zero no mark");

    reset_case();
    install_aops(true, true);
    unbounded_case(impl, out, 10, 4, 4);
    require_true(count_marked_folios() == 1, "lookahead full first mark");

    reset_case();
    install_aops(true, true);
    unbounded_case(impl, out, 10, 4, 5);
    require_true(count_marked_folios() == 0, "lookahead beyond nr no mark");

    /* A present non-value folio flushes the current batch and is skipped, not
     * consumed or removed by that flush. */
    reset_case();
    install_aops(true, true);
    void *present = install_cache_folio(11, 1, 0);
    unbounded_case(impl, out, 10, 4, 0);
    require_true((uintptr_t)xa_find((uint64_t)(uintptr_t)mapping_storage + 8, 11) != 0,
                 "present collision retained");
    (void)present;

    /* An xa value entry is not a present folio and may be overwritten. */
    reset_case();
    install_aops(true, true);
    xa_insert_value((uint64_t)(uintptr_t)mapping_storage + 8, 11, 0x101);
    unbounded_case(impl, out, 10, 3, 0);

    /* ENOMEM insertion failure terminates allocation; ordinary insertion
     * failure puts the new folio, flushes the preceding batch, and skips. */
    reset_case();
    install_aops(true, true);
    add_fail_at = 2;
    add_fail_error = -ENOMEM_C;
    unbounded_case(impl, out, 20, 5, 0);
    require_true(alloc_call_count == 2, "ENOMEM stops allocation loop");

    reset_case();
    install_aops(true, true);
    add_fail_at = 2;
    add_fail_error = -EEXIST_C;
    unbounded_case(impl, out, 20, 5, 0);
    require_true(alloc_call_count >= 4, "nonfatal insertion failure continues");

    reset_case();
    install_aops(true, true);
    alloc_fail_at = 2;
    unbounded_case(impl, out, 20, 5, 0);
    require_true(alloc_call_count == 2, "allocator failure stops loop");

    /* Workingset propagation is accumulated into rac and reset by read_pages;
     * dropbehind is propagated to each newly allocated folio. */
    reset_case();
    install_aops(true, true);
    alloc_set_workingset = true;
    rac_storage.dropbehind = 1;
    unbounded_case(impl, out, 30, 2, 0);
    require_true(rac_storage.workingset == 0, "workingset reset after read_pages");

    /* Nested and non-nested NOFS restoration. */
    reset_case();
    install_aops(true, true);
    wr32(task_storage, 0x2c, PF_MEMALLOC_NOFS_C | 0x2000);
    unbounded_case(impl, out, 40, 1, 0);
    require_true((rd32(task_storage, 0x2c) & PF_MEMALLOC_NOFS_C) != 0,
                 "nested NOFS bit preserved");

    reset_case();
    install_aops(true, true);
    wr32(task_storage, 0x2c, 0x2000);
    unbounded_case(impl, out, 40, 1, 0);
    require_true((rd32(task_storage, 0x2c) & PF_MEMALLOC_NOFS_C) == 0,
                 "new NOFS bit restored clear");
}

/* ---- do/force/order composition ------------------------------------------ */

static void sc_do_force_order(const struct implementation *impl, struct result *out)
{
    active_impl = impl;

    /* Empty inode size and beyond-EOF starts return before lock/IO. */
    reset_case();
    install_aops(true, true);
    wr64(inode_storage, 0x38, 0);
    rac_storage.index = 0;
    impl->do_ra(&rac_storage, 5, 2);
    require_true(count_event_code(EV_DOWN_READ) == 0, "zero i_size no lock");
    capture_case(out);

    reset_case();
    install_aops(true, true);
    wr64(inode_storage, 0x38, PAGE_SIZE_C);
    rac_storage.index = 1;
    impl->do_ra(&rac_storage, 5, 2);
    require_true(count_event_code(EV_DOWN_READ) == 0, "beyond EOF no lock");
    capture_case(out);

    /* Clipping to EOF suppresses the lookahead marker; non-clipping preserves it. */
    reset_case();
    install_aops(true, true);
    wr64(inode_storage, 0x38, 2 * PAGE_SIZE_C);
    rac_storage.index = 0;
    impl->do_ra(&rac_storage, 10, 3);
    require_true(alloc_call_count == 2, "EOF clipped allocation count");
    require_true(count_marked_folios() == 0, "EOF suppresses lookahead mark");
    capture_case(out);

    reset_case();
    install_aops(true, true);
    wr64(inode_storage, 0x38, 4 * PAGE_SIZE_C);
    rac_storage.index = 0;
    impl->do_ra(&rac_storage, 1, 1);
    require_true(count_marked_folios() == 1, "non-EOF lookahead mark preserved");
    capture_case(out);

    /* force_page_cache_ra still performs inode_to_bdi before rejecting an
     * address space with neither read_folio nor readahead. */
    reset_case();
    install_aops(false, false);
    impl->force_ra(&rac_storage, 7);
    require_true(count_event_code(EV_INODE_TO_BDI) == 1, "force probes bdi before op rejection");
    require_true(count_event_code(EV_DOWN_READ) == 0, "no ops means no forced IO");
    capture_case(out);

    /* max_pages=max(io_pages,ra_pages), then min(request,max_pages).  EOF is
     * deliberately large so full chunk consumption makes the 512-page
     * split observable through exactly two lock pairs. */
    reset_case();
    install_aops(true, true);
    wr64(inode_storage, 0x38, 2000 * PAGE_SIZE_C);
    wr64(bdi_storage, 0x30, 8);
    wr64(bdi_storage, 0x38, 20);
    ra_storage.ra_pages = 8;
    impl->force_ra(&rac_storage, 50);
    require_true(count_event_code(EV_DOWN_READ) == 1, "force capped by io_pages");
    capture_case(out);

    reset_case();
    install_aops(true, true);
    wr64(inode_storage, 0x38, 2000 * PAGE_SIZE_C);
    wr64(bdi_storage, 0x30, 1024);
    wr64(bdi_storage, 0x38, 1024);
    ra_storage.ra_pages = 1024;
    impl->force_ra(&rac_storage, 600);
    require_true(count_event_code(EV_DOWN_READ) == 2 && alloc_call_count == 600,
                 "force 512-page chunk split total");
    capture_case(out);

    /* Active-config page_cache_ra_order is fallback-only: zero size is a
     * no-op, nonzero size invokes ordinary readahead with async_size. */
    reset_case();
    install_aops(true, true);
    wr64(inode_storage, 0x38, 32 * PAGE_SIZE_C);
    ra_storage.size = 0;
    ra_storage.async_size = 0;
    ra_storage.order = 9;
    rac_storage.index = 3;
    impl->ra_order(&rac_storage, &ra_storage);
    require_true(count_event_code(EV_DOWN_READ) == 0, "ra_order zero size no-op");
    require_true(ra_storage.order == 0, "ra_order zeroes order");
    capture_case(out);

    reset_case();
    install_aops(true, true);
    wr64(inode_storage, 0x38, 32 * PAGE_SIZE_C);
    ra_storage.size = 4;
    ra_storage.async_size = 2;
    ra_storage.order = 9;
    rac_storage.index = 3;
    impl->ra_order(&rac_storage, &ra_storage);
    require_true(alloc_call_count == 4, "ra_order fallback allocates size");
    capture_case(out);
}

/* ---- synchronous on-demand state machine --------------------------------- */

static void sync_base(unsigned long index, unsigned long req,
                      uint32_t ra_pages, uint64_t io_pages, int64_t prev_pos)
{
    (void)req;
    rac_storage.index = index;
    rac_storage.nr_pages = 0;
    rac_storage.batch_count = 0;
    ra_storage.start = 0;
    ra_storage.size = 0;
    ra_storage.async_size = 0;
    ra_storage.ra_pages = ra_pages;
    ra_storage.order = 0;
    ra_storage.prev_pos = prev_pos;
    wr64(bdi_storage, 0x30, ra_pages);
    wr64(bdi_storage, 0x38, io_pages);
    wr64(inode_storage, 0x38, 512 * PAGE_SIZE_C);
    install_aops(true, true);
}

static void sc_sync(const struct implementation *impl, struct result *out)
{
    active_impl = impl;

    /* Readahead disabled without a file is a complete no-op. */
    reset_case();
    sync_base(9, 4, 0, 64, 0);
    rac_storage.file = NULL;
    impl->sync_ra(&rac_storage, 4);
    require_true(count_event_code(EV_DOWN_READ) == 0, "disabled no-file sync no-op");
    capture_case(out);

    /* Disabled with a file degrades to a one-page forced request. */
    reset_case();
    sync_base(9, 4, 0, 64, 0);
    impl->sync_ra(&rac_storage, 4);
    require_true(alloc_call_count == 1, "disabled file forced one page");
    capture_case(out);

    /* FMODE_RANDOM uses forced readahead for the original request. */
    reset_case();
    sync_base(9, 4, 8, 64, 0);
    wr32(file_storage, 4, 1 | (1U << 12));
    impl->sync_ra(&rac_storage, 3);
    require_true(alloc_call_count == 3, "random forced original request");
    capture_case(out);

    /* Start-of-file trivial case: req=2,max32 -> initial size 4/async 2. */
    reset_case();
    sync_base(0, 2, 32, 64, -1);
    impl->sync_ra(&rac_storage, 2);
    require_true(ra_storage.size == 4 && ra_storage.async_size == 2,
                 "initial window req2 max32");
    capture_case(out);

    /* Sequential cache miss: roundup(3)=4 then doubled to 8, async 5. */
    reset_case();
    sync_base(10, 3, 32, 64, 9 * (int64_t)PAGE_SIZE_C);
    impl->sync_ra(&rac_storage, 3);
    require_true(ra_storage.size == 8 && ra_storage.async_size == 5,
                 "initial window req3 sequential");
    capture_case(out);

    /* Oversized request: initial window is capped to max and async half. */
    reset_case();
    sync_base(10, 40, 32, 64, 9 * (int64_t)PAGE_SIZE_C);
    impl->sync_ra(&rac_storage, 40);
    require_true(ra_storage.size == 40 && ra_storage.async_size == 20,
                 "oversized request capped");
    capture_case(out);

    /* Cached-history query: contig=9, req=2 -> size 11, async 1. */
    reset_case();
    sync_base(20, 2, 32, 64, 0);
    prev_miss_script = 10;
    impl->sync_ra(&rac_storage, 2);
    require_true(count_event_code(EV_PREV_MISS) == 1, "sync queries prev_miss");
    require_true(ra_storage.size == 11 && ra_storage.async_size == 1,
                 "cached-history window");
    capture_case(out);

    /* miss==ULONG_MAX means cached from file start and doubles contig before
     * the max_pages clamp. */
    reset_case();
    sync_base(20, 2, 32, 64, 0);
    prev_miss_script = -1;
    impl->sync_ra(&rac_storage, 2);
    require_true(ra_storage.size == 32 && ra_storage.async_size == 1,
                 "whole-file cached max clamp");
    capture_case(out);

    /* Small random/contiguous-insufficient read performs direct readahead and
     * deliberately does not populate the persistent window state. */
    reset_case();
    sync_base(20, 16, 32, 64, 0);
    prev_miss_script = 10;
    impl->sync_ra(&rac_storage, 16);
    require_true(ra_storage.size == 0 && count_event_code(EV_PREV_MISS) == 1,
                 "small random does not populate ra state");
    capture_case(out);

    /* The query RCU composition reaches zero only when the controlled initial
     * preempt count is zero, and then invokes the conditional thunk exactly. */
    reset_case();
    sync_base(20, 2, 32, 64, 0);
    prev_miss_script = 10;
    __preempt_count = 0;
    impl->sync_ra(&rac_storage, 2);
    require_true(count_event_code(EV_PREEMPT_THUNK) == 1, "RCU thunk at zero");
    capture_case(out);

    /* Hardware-io exception: ra_pages=4, io=10, req=8 raises max_pages to 8
     * and yields initial size 8/async 4. */
    reset_case();
    sync_base(10, 8, 4, 10, 9 * (int64_t)PAGE_SIZE_C);
    impl->sync_ra(&rac_storage, 8);
    require_true(ra_storage.size == 8 && ra_storage.async_size == 4,
                 "io_pages exception window");
    capture_case(out);

    /* req_count zero exercises the x86 shift edge in roundup_pow_of_two: the
     * active machine result is still initial size 4. */
    reset_case();
    sync_base(0, 0, 32, 64, -1);
    impl->sync_ra(&rac_storage, 0);
    require_true(ra_storage.size == 4 && ra_storage.async_size == 4,
                 "zero request roundup machine edge");
    capture_case(out);
}

/* ---- asynchronous marker-triggered state machine ------------------------- */

static void async_base(unsigned long index, unsigned long req,
                       uint64_t start, uint32_t size, uint32_t async,
                       uint16_t order, uint32_t ra_pages, uint64_t io_pages)
{
    (void)req;
    rac_storage.index = index;
    rac_storage.nr_pages = 0;
    rac_storage.batch_count = 0;
    ra_storage.start = start;
    ra_storage.size = size;
    ra_storage.async_size = async;
    ra_storage.ra_pages = ra_pages;
    ra_storage.order = order;
    ra_storage.prev_pos = -1;
    wr64(bdi_storage, 0x30, ra_pages);
    wr64(bdi_storage, 0x38, io_pages);
    wr64(inode_storage, 0x38, 4096 * PAGE_SIZE_C);
    install_aops(true, true);
}

static void *marked_folio(uint64_t flags, uint8_t order)
{
    return reserve_folio(0, flags | (1ULL << 16), order, 1);
}

static void sc_async(const struct implementation *impl, struct result *out)
{
    active_impl = impl;

    /* Disabled readahead returns before testing writeback or clearing the
     * marker bit. */
    reset_case();
    async_base(5, 1, 0, 0, 0, 0, 0, 64);
    void *f = marked_folio(1, 0);
    impl->async_ra(&rac_storage, f, 1);
    require_true((rd64(f, 0) & (1ULL << 16)) != 0, "disabled async preserves marker");
    capture_case(out);

    /* Writeback is the PG_reclaim alias guard: return before marker clear. */
    reset_case();
    async_base(5, 1, 0, 8, 4, 0, 32, 64);
    f = marked_folio(1 | (1ULL << 1), 0);
    impl->async_ra(&rac_storage, f, 1);
    require_true((rd64(f, 0) & (1ULL << 16)) != 0, "writeback async preserves marker");
    capture_case(out);

    /* Expected small-folio callback: start10,size8,async4 => expected14.
     * The window ramps to 16 and is tail-aligned down to 14 at order+2=2. */
    reset_case();
    async_base(14, 1, 10, 8, 4, 0, 32, 64);
    f = marked_folio(1, 0);
    impl->async_ra(&rac_storage, f, 1);
    require_true((rd64(f, 0) & (1ULL << 16)) == 0, "async marker cleared");
    require_true(ra_storage.start == 18 && ra_storage.size == 14 &&
                 ra_storage.async_size == 14 && ra_storage.order == 0,
                 "expected small async window");
    capture_case(out);

    /* Large order-1 folio rounds the expected marker position down to an even
     * page index before the equality test. */
    reset_case();
    async_base(14, 1, 10, 8, 3, 0, 32, 64);
    f = marked_folio(1 | (1ULL << 6), 1);
    impl->async_ra(&rac_storage, f, 1);
    require_true(ra_storage.start == 18, "large folio expected rounding hit");
    capture_case(out);

    /* Same odd expected position but a small folio misses the equality test,
     * causing the next-miss query path instead. */
    reset_case();
    async_base(14, 2, 10, 8, 3, 0, 32, 64);
    f = marked_folio(1, 0);
    next_miss_script = 24;
    impl->async_ra(&rac_storage, f, 2);
    require_true(count_event_code(EV_NEXT_MISS) == 1, "async queries next miss");
    require_true(ra_storage.start == 24, "interleaved start adopted");
    capture_case(out);

    /* next_miss==0 means no usable async continuation. */
    reset_case();
    async_base(20, 2, 10, 8, 4, 0, 32, 64);
    f = marked_folio(1, 0);
    next_miss_script = 0;
    impl->async_ra(&rac_storage, f, 2);
    require_true(ra_storage.start == 10 && ra_storage.size == 8,
                 "zero next miss leaves state");
    capture_case(out);

    /* A gap larger than max_pages is also ignored. */
    reset_case();
    async_base(20, 2, 10, 8, 4, 0, 8, 8);
    f = marked_folio(1, 0);
    next_miss_script = 30;
    impl->async_ra(&rac_storage, f, 2);
    require_true(ra_storage.start == 10 && ra_storage.size == 8,
                 "too-far next miss leaves state");
    capture_case(out);

    /* Interleaved success: distance4 + req2 = cur6, doubled to12 because it
     * is in the middle ramp region.  order increments and alignment trimming
     * is exercised with a power-of-two max window. */
    reset_case();
    async_base(20, 2, 0, 0, 0, 0, 32, 64);
    f = marked_folio(1, 0);
    next_miss_script = 24;
    impl->async_ra(&rac_storage, f, 2);
    require_true(ra_storage.start == 24 && ra_storage.size != 0,
                 "interleaved async success");
    capture_case(out);

    /* Non-power-of-two max_pages=12 has ffs(max)-1==1, so order+2 is clamped
     * to alignment 4 rather than 8. */
    reset_case();
    async_base(20, 2, 0, 0, 0, 2, 8, 12);
    wr64(bdi_storage, 0x30, 8);
    f = marked_folio(1, 0);
    next_miss_script = 24;
    impl->async_ra(&rac_storage, f, 16);
    require_true(ra_storage.start == 24 && (ra_storage.start + ra_storage.size) % 4 == 0,
                 "nonpower max alignment");
    capture_case(out);

    /* RCU thunk edge for the async query path. */
    reset_case();
    async_base(20, 2, 0, 0, 0, 0, 32, 64);
    f = marked_folio(1, 0);
    next_miss_script = 24;
    __preempt_count = 0;
    impl->async_ra(&rac_storage, f, 2);
    require_true(count_event_code(EV_PREEMPT_THUNK) == 1, "async RCU thunk");
    capture_case(out);
}

/* ---- syscall validation surface ------------------------------------------ */

static uint64_t fd_word(uint32_t flags)
{
    return (uint64_t)(uintptr_t)file_storage | flags;
}

static void ksys_case(const struct implementation *impl, struct result *out,
                      uint64_t word, uint32_t fmode, uint16_t imode, uint32_t iflags,
                      bool mapping_present, bool aops_present, int advice_ret,
                      const char *model, long expected)
{
    reset_case();
    fdget_script = word;
    wr32(file_storage, 4, fmode);
    wr16(inode_storage, 0, imode);
    wr32(inode_storage, 4, iflags);
    if (!mapping_present)
        wr64(file_storage, 0x10, 0);
    if (!aops_present)
        wr64(mapping_storage, 0x60, 0);
    vfs_fadvise_script = advice_ret;
    long rc = impl->ksys(7, 0x12345000, 6 * PAGE_SIZE_C);
    require_true(rc == expected, model);
    capture_case(out);
}

static void sc_ksys(const struct implementation *impl, struct result *out)
{
    /* Empty fd: -EBADF, no file validation and no fput. */
    ksys_case(impl, out, 0, 1, 0x8000, 0, true, true, 0,
              "empty fd EBADF", -9);
    require_true(count_event_code(EV_FPUT) == 0, "empty fd no fput");

    /* Valid regular file, borrowed and cloned reference variants. */
    ksys_case(impl, out, fd_word(0), 1, 0x8000, 0, true, true, 0,
              "valid regular borrowed", 0);
    require_true(count_event_code(EV_FPUT) == 0, "borrowed fd no fput");

    ksys_case(impl, out, fd_word(1), 1, 0x8000, 0, true, true, 0,
              "valid regular cloned", 0);
    require_true(count_event_code(EV_FPUT) == 1, "cloned fd fput");

    /* vfs_fadvise errno is sign-extended into the ssize_t return. */
    ksys_case(impl, out, fd_word(1), 1, 0x8000, 0, true, true, -22,
              "vfs error propagation", -22);

    /* Block device accepted; directory/char and anonymous inode rejected. */
    ksys_case(impl, out, fd_word(1), 1, 0x6000, 0, true, true, 0,
              "valid block device", 0);
    ksys_case(impl, out, fd_word(1), 1, 0x4000, 0, true, true, 0,
              "directory EINVAL", -22);
    ksys_case(impl, out, fd_word(1), 1, 0x2000, 0, true, true, 0,
              "char device EINVAL", -22);
    ksys_case(impl, out, fd_word(1), 1, 0x8000, 1U << 19, true, true, 0,
              "anonymous inode EINVAL", -22);

    /* Read mode, mapping, and aops validation classes. */
    ksys_case(impl, out, fd_word(1), 0, 0x8000, 0, true, true, 0,
              "unreadable fd EBADF", -9);
    ksys_case(impl, out, fd_word(1), 1, 0x8000, 0, false, true, 0,
              "missing mapping EINVAL", -22);
    ksys_case(impl, out, fd_word(1), 1, 0x8000, 0, true, false, 0,
              "missing aops EINVAL", -22);

    /* POS_UNLOCK bit is part of the fd word but fdput() must ignore it in the
     * plain fd cleanup class. */
    ksys_case(impl, out, fd_word(2), 1, 0x8000, 0, true, true, 0,
              "plain fd ignores pos bit", 0);
    require_true(count_event_code(EV_FPUT) == 0, "pos bit alone no fput");

    /* Negative descriptor bit pattern reaches fdget as an unsigned int. */
    reset_case();
    fdget_script = 0;
    require_true(impl->ksys(-1, 0, 0) == -9, "negative fd EBADF");
    capture_case(out);

    /* Wrapper decode: fd=di, offset=si, count=dx exactly. */
    reset_case();
    uint64_t regs[32];
    hz(regs, sizeof(regs));
    regs[14] = 7;
    regs[13] = 0x12345000;
    regs[12] = 6 * PAGE_SIZE_C;
    fdget_script = fd_word(1);
    wr32(file_storage, 4, 1);
    wr16(inode_storage, 0, 0x8000);
    vfs_fadvise_script = 0;
    long rc = impl->sys(regs);
    require_true(rc == 0, "syscall wrapper valid path");
    capture_case(out);
}

/* ---- readahead_expand leading/trailing edge machine ---------------------- */

static void expand_base(uint64_t index, uint32_t nr, bool with_ra)
{
    rac_storage.index = index;
    rac_storage.nr_pages = nr;
    rac_storage.batch_count = 0;
    rac_storage.workingset = 0;
    rac_storage.dropbehind = 0;
    rac_storage.ra = with_ra ? (void *)&ra_storage : NULL;
    ra_storage.start = index;
    ra_storage.size = nr;
    ra_storage.async_size = nr;
    ra_storage.ra_pages = 32;
    wr64(inode_storage, 0x38, 4096 * PAGE_SIZE_C);
    install_aops(true, true);
}

static void sc_expand(const struct implementation *impl, struct result *out)
{
    active_impl = impl;

    /* Leading expansion by two pages then trailing expansion by one. */
    reset_case();
    expand_base(20, 2, true);
    impl->expand(&rac_storage, 18 * (int64_t)PAGE_SIZE_C,
                 4 * PAGE_SIZE_C + 123);
    require_true(rac_storage.index == 18 && rac_storage.nr_pages == 5,
                 "expand both edges final geometry");
    require_true(ra_storage.size == 3 && ra_storage.async_size == 3,
                 "expand trailing raises ra sizes once");
    capture_case(out);

    /* No expansion requested: geometry and ra state remain unchanged. */
    reset_case();
    expand_base(20, 2, true);
    impl->expand(&rac_storage, 20 * (int64_t)PAGE_SIZE_C, 2 * PAGE_SIZE_C);
    require_true(rac_storage.index == 20 && rac_storage.nr_pages == 2,
                 "expand no-op geometry");
    capture_case(out);

    /* Leading ordinary cache occupant terminates expansion before allocation. */
    reset_case();
    expand_base(20, 2, true);
    install_cache_folio(19, 1, 0);
    impl->expand(&rac_storage, 18 * (int64_t)PAGE_SIZE_C, 4 * PAGE_SIZE_C);
    require_true(alloc_call_count == 0 && rac_storage.nr_pages == 2,
                 "leading occupant stops expansion");
    capture_case(out);

    /* xa value entries are ignored as non-present placeholders. */
    reset_case();
    expand_base(20, 2, true);
    xa_insert_value((uint64_t)(uintptr_t)mapping_storage + 8, 19, 0x55);
    impl->expand(&rac_storage, 19 * (int64_t)PAGE_SIZE_C, 3 * PAGE_SIZE_C);
    require_true(alloc_call_count != 0, "leading xa value does not stop expansion");
    capture_case(out);

    /* Allocation and insertion failures terminate with the pre-failure state. */
    reset_case();
    expand_base(20, 2, true);
    alloc_fail_at = 1;
    impl->expand(&rac_storage, 19 * (int64_t)PAGE_SIZE_C, 4 * PAGE_SIZE_C);
    require_true(rac_storage.index == 20 && rac_storage.nr_pages == 2,
                 "leading allocation failure state");
    capture_case(out);

    reset_case();
    expand_base(20, 2, true);
    add_fail_at = 1;
    add_fail_error = -ENOMEM_C;
    impl->expand(&rac_storage, 19 * (int64_t)PAGE_SIZE_C, 4 * PAGE_SIZE_C);
    require_true(rac_storage.index == 20 && rac_storage.nr_pages == 2,
                 "leading insertion failure state");
    capture_case(out);

    /* Trailing ordinary occupant terminates before allocation. */
    reset_case();
    expand_base(20, 2, true);
    install_cache_folio(22, 1, 0);
    impl->expand(&rac_storage, 20 * (int64_t)PAGE_SIZE_C, 4 * PAGE_SIZE_C);
    require_true(alloc_call_count == 0 && rac_storage.nr_pages == 2,
                 "trailing occupant stops expansion");
    capture_case(out);

    /* ra==NULL still expands ractl but does not touch ra storage. */
    reset_case();
    expand_base(20, 2, false);
    impl->expand(&rac_storage, 20 * (int64_t)PAGE_SIZE_C, 4 * PAGE_SIZE_C);
    require_true(rac_storage.nr_pages == 4 && ra_storage.size == 2,
                 "null ra trailing expansion");
    capture_case(out);

    /* Workingset propagation and dropbehind insertion on expansion. */
    reset_case();
    expand_base(20, 2, true);
    alloc_set_workingset = true;
    rac_storage.dropbehind = 1;
    impl->expand(&rac_storage, 19 * (int64_t)PAGE_SIZE_C, 4 * PAGE_SIZE_C);
    require_true(rac_storage.workingset == 1, "expand sets workingset byte");
    capture_case(out);

    /* Negative new_start is converted to unsigned before the upstream
     * PAGE_SIZE division because PAGE_SIZE is an unsigned long type. */
    reset_case();
    expand_base(20, 2, true);
    alloc_fail_at = 1;
    impl->expand(&rac_storage, -4096, PAGE_SIZE_C);
    capture_case(out);
}


/* ---- adversarial integer-width and boundary matrix ----------------------- */

struct sync_edge_case {
    unsigned long index;
    unsigned long req;
    uint32_t ra_pages;
    uint64_t io_pages;
    int64_t prev_pos;
    long miss;
};

static void sc_edges(const struct implementation *impl, struct result *out)
{
    active_impl = impl;

    /* Small maximum windows exercise every get_init_ra_size scaling branch,
     * including max/32==0 and max/4==0.  EOF remains small so even huge
     * request states cannot create unbounded host work. */
    static const struct sync_edge_case init_edges[] = {
        { 0, 1, 1, 1, -1, 0 },
        { 0, 1, 2, 2, -1, 0 },
        { 0, 2, 3, 3, -1, 0 },
        { 0, 3, 7, 7, -1, 0 },
        { 0, 3, 8, 8, -1, 0 },
        { 0, 3, 16, 16, -1, 0 },
        { 0, 1, 32, 32, -1, 0 },
        { 0, 0xffffffffUL, 32, 32, -1, 0 },
        { 0, 1UL << 63, 32, 32, -1, 0 },
        { 0, 0xfffffffffffffffeUL, 32, 32, -1, 0 },
    };
    for (uint32_t n = 0; n < sizeof(init_edges) / sizeof(init_edges[0]); n++) {
        const struct sync_edge_case *c = &init_edges[n];
        reset_case();
        sync_base(c->index, c->req, c->ra_pages, c->io_pages, c->prev_pos);
        wr64(inode_storage, 0x38, 16 * PAGE_SIZE_C);
        impl->sync_ra(&rac_storage, c->req);
        capture_case(out);
    }

    /* Cached-history arithmetic: equality at contig<=req, first successful
     * query, whole-range saturation, and unsigned wrap when the reported miss
     * is at or after the faulting index. */
    static const struct sync_edge_case query_edges[] = {
        { 8, 2, 32, 64, 0, 6 },
        { 8, 2, 32, 64, 0, 5 },
        { 8, 2, 32, 64, 0, 4 },
        { 8, 2, 32, 64, 0, 0 },
        { 8, 2, 32, 64, 0, 8 },
        { 8, 2, 32, 64, 0, 9 },
        { 8, 2, 1, 1, 0, 0 },
        { 8, 2, 3, 3, 0, 0 },
    };
    for (uint32_t n = 0; n < sizeof(query_edges) / sizeof(query_edges[0]); n++) {
        const struct sync_edge_case *c = &query_edges[n];
        reset_case();
        sync_base(c->index, c->req, c->ra_pages, c->io_pages, c->prev_pos);
        wr64(inode_storage, 0x38, 16 * PAGE_SIZE_C);
        prev_miss_script = c->miss;
        impl->sync_ra(&rac_storage, c->req);
        capture_case(out);
    }

    /* EOF indexing is byte-granular around PAGE_SIZE boundaries. */
    static const uint64_t eof_edges[] = {
        1, PAGE_SIZE_C - 1, PAGE_SIZE_C, PAGE_SIZE_C + 1,
        2 * PAGE_SIZE_C - 1, 2 * PAGE_SIZE_C, 2 * PAGE_SIZE_C + 1,
        0xfffffffffffffff8ULL,
    };
    for (uint32_t n = 0; n < sizeof(eof_edges) / sizeof(eof_edges[0]); n++) {
        for (uint32_t index = 0; index <= 2; index++) {
            reset_case();
            install_aops(true, true);
            wr64(inode_storage, 0x38, eof_edges[n]);
            rac_storage.index = index;
            impl->do_ra(&rac_storage, 3, 1);
            capture_case(out);
        }
    }

    /* Async wrap and tiny-window edges.  A next_miss before the current index
     * wraps the distance and must be rejected; order overflow is visible in
     * the exact u16 machine state. */
    reset_case();
    async_base(20, 2, 0, 0, 0, 0, 32, 64);
    void *f = marked_folio(1, 0);
    next_miss_script = 5;
    impl->async_ra(&rac_storage, f, 2);
    require_true(ra_storage.start == 0 && ra_storage.size == 0,
                 "wrapped next_miss distance rejected");
    capture_case(out);

    reset_case();
    async_base(20, 2, 0, 0, 0, 65534, 32, 64);
    f = marked_folio(1, 0);
    next_miss_script = 21;
    impl->async_ra(&rac_storage, f, 2);
    capture_case(out);

    static const uint32_t tiny_max[] = { 1, 2, 3, 4 };
    for (uint32_t n = 0; n < sizeof(tiny_max) / sizeof(tiny_max[0]); n++) {
        reset_case();
        async_base(20, 2, 0, 0, 0, 0, tiny_max[n], tiny_max[n]);
        wr64(inode_storage, 0x38, 16 * PAGE_SIZE_C);
        f = marked_folio(1, 0);
        next_miss_script = 21;
        impl->async_ra(&rac_storage, f, 2);
        capture_case(out);
    }

    /* Unbounded integer-width edges: maximum lookahead disables marking;
     * near-ULONG_MAX indexes wrap the probe address in exact machine arithmetic;
     * allocator failure terminates an astronomically large request promptly. */
    reset_case();
    install_aops(true, true);
    unbounded_case(impl, out, 30, 3, 0xffffffffffffffffUL);

    reset_case();
    install_aops(true, true);
    unbounded_case(impl, out, 0xfffffffffffffffeUL, 2, 0);

    reset_case();
    install_aops(true, true);
    alloc_fail_at = 1;
    unbounded_case(impl, out, 40, 0xffffffffffffffffUL, 0);

    /* Syscall count is a size_t-to-loff_t conversion, not a positive-length
     * validator.  Exercise sign-bit and negative-offset bit patterns. */
    reset_case();
    fdget_script = fd_word(1);
    wr32(file_storage, 4, 1);
    wr16(inode_storage, 0, 0x8000);
    vfs_fadvise_script = 0;
    require_true(impl->ksys(7, -4096, 1UL << 63) == 0,
                 "sign-bit count conversion path");
    capture_case(out);

    reset_case();
    fdget_script = fd_word(1);
    wr32(file_storage, 4, 1);
    wr16(inode_storage, 0, 0x8000);
    vfs_fadvise_script = 0;
    require_true(impl->ksys(-2147483647 - 1, -1, 0xffffffffffffffffUL) == 0,
                 "INT_MIN fd and all-ones syscall operands");
    capture_case(out);

    /* Expansion length overflow: (len + PAGE_SIZE-1) wraps before division in
     * the upstream unsigned-long expression. */
    reset_case();
    expand_base(20, 2, true);
    impl->expand(&rac_storage, 20 * (int64_t)PAGE_SIZE_C,
                 0xffffffffffffffffUL);
    require_true(rac_storage.nr_pages == 2, "expanded length wrap target zero");
    capture_case(out);

    /* Leading-only edge with new_len zero. */
    reset_case();
    expand_base(20, 2, true);
    impl->expand(&rac_storage, 19 * (int64_t)PAGE_SIZE_C, 0);
    require_true(rac_storage.index == 19 && rac_storage.nr_pages == 3,
                 "leading-only zero-length expansion");
    capture_case(out);
}

/* ---- terminal BUG machine-edge probes ------------------------------------ */

static int trap_probe_batch(const struct implementation *impl)
{
    reset_case();
    rac_storage.nr_pages = 1;
    rac_storage.batch_count = 2;
    pid_t pid = fork();
    if (pid == 0) {
        impl->readahead_folio(&rac_storage);
        _exit(0);
    }
    int st = 0;
    require_true(waitpid(pid, &st, 0) == pid, "trap probe waitpid");
    return st;
}

static void sc_traps(const struct implementation *impl, struct result *out)
{
    int st = trap_probe_batch(impl);
    require_true(WIFSIGNALED(st) && WTERMSIG(st) == SIGILL,
                 "batch_count BUG uses UD2/SIGILL");
    putv(out, st);
    capture_events(out);
}

/* ---- scenario driver ------------------------------------------------------ */

static const struct implementation oracle_impl = {
    .name = "oracle",
    .file_ra_init = oracle_file_ra_state_init,
    .folio_put = oracle_folio_put,
    .ractl_alloc = oracle_ractl_alloc_alias,
    .readahead_folio = oracle_readahead_folio,
    .read_pages = oracle_read_pages,
    .ra_unbounded = oracle_page_cache_ra_unbounded,
    .do_ra = oracle_do_page_cache_ra,
    .force_ra = oracle_force_page_cache_ra,
    .ra_order = oracle_page_cache_ra_order,
    .sync_ra = oracle_page_cache_sync_ra,
    .async_ra = oracle_page_cache_async_ra,
    .ksys = oracle_ksys_readahead,
    .sys = oracle___x64_sys_readahead,
    .expand = oracle_readahead_expand,
};

static const struct implementation rust_impl = {
    .name = "rust",
    .file_ra_init = file_ra_state_init,
    .folio_put = folio_put,
    .ractl_alloc = ractl_alloc_alias,
    .readahead_folio = readahead_folio,
    .read_pages = read_pages,
    .ra_unbounded = page_cache_ra_unbounded,
    .do_ra = do_page_cache_ra,
    .force_ra = force_page_cache_ra,
    .ra_order = page_cache_ra_order,
    .sync_ra = page_cache_sync_ra,
    .async_ra = page_cache_async_ra,
    .ksys = ksys_readahead,
    .sys = __x64_sys_readahead,
    .expand = readahead_expand,
};

typedef void (*scenario_fn)(const struct implementation *, struct result *);

static void run_scenario(const char *name, scenario_fn fn)
{
    struct result *oracle = calloc(1, sizeof(*oracle));
    struct result *rust = calloc(1, sizeof(*rust));
    require_true(oracle != NULL && rust != NULL, "scenario result allocation");

    reset_case();
    fn(&oracle_impl, oracle);

    reset_case();
    fn(&rust_impl, rust);

    compare_results(oracle, rust, name);
    fprintf(stderr, "scenario %-28s values=%u\n", name, oracle->nr_values);
    free(oracle);
    free(rust);
}

int main(void)
{
    run_scenario("helpers", sc_helpers);
    run_scenario("read-pages", sc_read_pages);
    run_scenario("unbounded", sc_unbounded);
    run_scenario("do-force-order", sc_do_force_order);
    run_scenario("sync", sc_sync);
    run_scenario("async", sc_async);
    run_scenario("ksys", sc_ksys);
    run_scenario("expand", sc_expand);
    run_scenario("integer-edges", sc_edges);
    run_scenario("traps", sc_traps);

    if (failures) {
        fprintf(stderr, "readahead differential FAIL: checks=%llu failures=%llu\n",
                (unsigned long long)checks, (unsigned long long)failures);
        return 1;
    }
    fprintf(stderr, "readahead differential PASS: checks=%llu failures=0\n",
            (unsigned long long)checks);
    return 0;
}
