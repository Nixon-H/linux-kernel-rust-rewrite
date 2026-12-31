// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential harness for mm/truncate.  Executes the renamed GCC
 * oracle object and the genuine Rust object against one controlled page-cache,
 * xarray, folio, inode, and address_space_operations environment.  This is
 * validation-only tooling: copied/renamed objects never enter the kernel build.
 */
#define _GNU_SOURCE
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stddef.h>

#define MAX_EVENTS 260000
#define MAX_VALUES 520000
#define MAX_FOLIOS 40
#define MAX_XENTRIES 128
#define PAGE_SIZE_C 4096UL
#define META_STRIDE 1024UL
#define CONTENT_STRIDE 65536UL
#define FB_CAPACITY 31

#define PG_LOCKED_C 0
#define PG_WRITEBACK_C 1
#define PG_DIRTY_C 4
#define PG_HEAD_C 6
#define PG_PRIVATE_C 14
#define PG_PRIVATE2_C 15

#define FOLIO_FLAGS_OFF 0x00
#define FOLIO_LRU_OFF 0x08
#define FOLIO_MLOCK_OFF 0x10
#define FOLIO_MAPPING_OFF 0x18
#define FOLIO_INDEX_OFF 0x20
#define FOLIO_MAPCOUNT_OFF 0x30
#define FOLIO_REFCOUNT_OFF 0x34
#define FOLIO_LARGE_ORDER_OFF 0x40
#define FOLIO_LARGE_MAPCOUNT_OFF 0x50

#define MAPPING_HOST_OFF 0x00
#define MAPPING_IPAGES_OFF 0x08
#define MAPPING_XA_HEAD_OFF 0x10
#define MAPPING_NRPAGES_OFF 0x50
#define MAPPING_AOPS_OFF 0x60
#define MAPPING_FLAGS_OFF 0x68

#define INODE_MODE_OFF 0x00
#define INODE_MAPPING_OFF 0x20
#define INODE_SIZE_OFF 0x38
#define INODE_LOCK_OFF 0x68
#define INODE_BLKBITS_OFF 0x6e

#define AOPS_INVALIDATE_OFF 0x38
#define AOPS_FREE_FOLIO_OFF 0x48
#define AOPS_LAUNDER_OFF 0x60

#define XAS_XA_OFF 0x00
#define XAS_INDEX_OFF 0x08
#define XAS_OFFSET_OFF 0x12
#define XAS_NODE_OFF 0x18
#define XAS_UPDATE_OFF 0x28
#define XA_NODE_SLOTS_OFF 0x28
#define XAS_RESTART_C 3UL
#define XAS_ADVANCE_SENTINEL 7UL

#define AS_RELEASE_ALWAYS_C 6
#define AS_INACCESSIBLE_C 8
#define AS_EXITING_C 4

#define ENOENT_C 2
#define EIO_C 5
#define EBUSY_C 16
#define EINVAL_C 22

#define VALUE_ENTRY(n) (0x1000UL + (uint64_t)(n) * 0x10UL + 1UL)
#define IS_VALUE(e) (((uint64_t)(e) & 1UL) != 0)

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
static void wr8(void *base, size_t off, uint8_t v)
{
    *(volatile unsigned char *)((unsigned char *)base + off) = v;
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
static uint8_t rd8(const void *base, size_t off)
{
    return *(const volatile unsigned char *)((const unsigned char *)base + off);
}
static void wrptr(void *base, size_t off, const void *v)
{
    wr64(base, off, (uint64_t)(uintptr_t)v);
}
static void setbit(void *base, unsigned int bit)
{
    uint64_t v = rd64(base, FOLIO_FLAGS_OFF);
    wr64(base, FOLIO_FLAGS_OFF, v | (1ULL << bit));
}
static void clearbit(void *base, unsigned int bit)
{
    uint64_t v = rd64(base, FOLIO_FLAGS_OFF);
    wr64(base, FOLIO_FLAGS_OFF, v & ~(1ULL << bit));
}
static bool testbit(const void *base, unsigned int bit)
{
    return (rd64(base, FOLIO_FLAGS_OFF) & (1ULL << bit)) != 0;
}

/* Undefined data symbols consumed by the objects.  The artificial vmemmap is
 * a 1024-byte-strided folio metadata pool.  Each slot therefore advances the
 * fake PFN by 16 and the fake direct-map content address by exactly 64 KiB.
 */
uint64_t page_offset_base;
uint64_t vmemmap_base;

static unsigned char mapping_store[256] __attribute__((aligned(64)));
static unsigned char mapping2_store[256] __attribute__((aligned(64)));
static unsigned char inode_store[256] __attribute__((aligned(64)));
static unsigned char aops_store[128] __attribute__((aligned(64)));
static unsigned char xa_node_store[768] __attribute__((aligned(64)));
static unsigned char folio_meta[MAX_FOLIOS][META_STRIDE] __attribute__((aligned(64)));
static unsigned char folio_content[MAX_FOLIOS][CONTENT_STRIDE] __attribute__((aligned(4096)));
static bool folio_used[MAX_FOLIOS];

static void *mappingp(void) { return mapping_store; }
static void *mapping2p(void) { return mapping2_store; }
static void *inodep(void) { return inode_store; }
static void *aopsp(void) { return aops_store; }
static void *nodep(void) { return xa_node_store; }
static void *fp(unsigned int slot) { return folio_meta[slot]; }
static void *cp(unsigned int slot) { return folio_content[slot]; }

enum event_code {
    EV_FIND_LOCK = 1,
    EV_FIND_LOCK_RET = 2,
    EV_FIND_GET = 3,
    EV_FIND_GET_RET = 4,
    EV_BATCH_ENTRY = 5,
    EV_DELETE_BATCH = 6,
    EV_FILEMAP_RELEASE = 7,
    EV_UNMAP_FOLIO = 8,
    EV_TRY_UNMAP = 9,
    EV_MKCLEAN = 10,
    EV_DEACTIVATE = 11,
    EV_UPDATE_NODE = 12,
    EV_FILEMAP_GET = 13,
    EV_FILEMAP_GET_RET = 14,
    EV_REMOVE_FOLIO = 15,
    EV_REMOVE_FOLIO_INNER = 16,
    EV_BATCH_RELEASE = 17,
    EV_BATCH_REMOVE_EXC = 18,
    EV_CANCEL_DIRTY = 19,
    EV_LOCK_SLOW = 20,
    EV_MARK_DIRTY = 21,
    EV_FINAL_PUT = 22,
    EV_UNLOCK = 23,
    EV_WAIT_WB = 24,
    EV_INODE_LRU = 25,
    EV_REMOVE_MAPPING = 26,
    EV_UNMAP_PAGES = 27,
    EV_UNMAP_RANGE = 28,
    EV_XAS_FIND = 29,
    EV_XAS_FIND_RET = 30,
    EV_XAS_STORE = 31,
    EV_SPIN_LOCK = 32,
    EV_SPIN_LOCK_IRQ = 33,
    EV_SPIN_UNLOCK = 34,
    EV_SPIN_UNLOCK_IRQ = 35,
    EV_AOPS_INVALIDATE = 36,
    EV_AOPS_FREE = 37,
    EV_AOPS_LAUNDER = 38,
    EV_FOLIO_MAPPING = 39,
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
#define MAX_CASE_PREFIX 1024
static int64_t case_prefix[MAX_CASE_PREFIX];
static uint32_t case_prefix_count;
static uint32_t case_prefix_overflow;

/* Test-case return values are captured before the event/memory state. */
static void outv(int64_t v)
{
    if (case_prefix_count < MAX_CASE_PREFIX)
        case_prefix[case_prefix_count++] = v;
    else
        case_prefix_overflow++;
}
static void putv(struct result *out, int64_t v)
{
    if (out->nr_values < MAX_VALUES)
        out->values[out->nr_values++] = v;
    else
        out->overflow++;
}

/* ---- xarray/page-cache model ------------------------------------------- */

struct xentry {
    uint64_t mapping;
    uint64_t index;
    uint64_t entry;
    uint32_t order;
    uint8_t present;
};
static struct xentry xentries[MAX_XENTRIES];
static uint32_t nxentries;
static bool head_override_active;
static uint64_t head_override_bits;

static uint32_t folio_nr_pages_h(const void *f)
{
    if (!testbit(f, PG_HEAD_C))
        return 1;
    return 1U << rd8(f, FOLIO_LARGE_ORDER_OFF);
}
static int32_t folio_ref_h(const void *f)
{
    return (int32_t)rd32(f, FOLIO_REFCOUNT_OFF);
}
static void folio_ref_add_h(void *f, int32_t delta)
{
    uint32_t v = rd32(f, FOLIO_REFCOUNT_OFF);
    wr32(f, FOLIO_REFCOUNT_OFF, (uint32_t)((int32_t)v + delta));
}
static void sync_node_slots(void)
{
    hz(xa_node_store, sizeof(xa_node_store));
    for (uint32_t i = 0; i < nxentries; i++) {
        struct xentry *xe = &xentries[i];
        if (xe->present && xe->mapping == (uint64_t)(uintptr_t)mappingp() && xe->index < 64)
            wr64(nodep(), XA_NODE_SLOTS_OFF + xe->index * 8, xe->entry);
    }
}
static void sync_mapping_head(void)
{
    uint64_t head = 0;
    if (head_override_active) {
        head = head_override_bits;
    } else {
        for (uint32_t i = 0; i < nxentries; i++) {
            if (xentries[i].present && xentries[i].mapping == (uint64_t)(uintptr_t)mappingp()) {
                head = ((uint64_t)(uintptr_t)nodep()) | 2UL;
                break;
            }
        }
    }
    wr64(mappingp(), MAPPING_XA_HEAD_OFF, head);
    sync_node_slots();
}
static void xentry_add(uint64_t index, uint64_t entry, uint32_t order)
{
    if (nxentries >= MAX_XENTRIES) {
        fprintf(stderr, "xentry overflow\n");
        exit(2);
    }
    xentries[nxentries].mapping = (uint64_t)(uintptr_t)mappingp();
    xentries[nxentries].index = index;
    xentries[nxentries].entry = entry;
    xentries[nxentries].order = order;
    xentries[nxentries].present = 1;
    nxentries++;
    sync_mapping_head();
}
static void xentry_remove_entry(uint64_t mapping, uint64_t entry)
{
    for (uint32_t i = 0; i < nxentries; i++) {
        if (xentries[i].present && xentries[i].mapping == mapping && xentries[i].entry == entry)
            xentries[i].present = 0;
    }
    sync_mapping_head();
}
static struct xentry *xentry_next(uint64_t mapping, uint64_t pos, uint64_t end)
{
    struct xentry *best = NULL;
    for (uint32_t i = 0; i < nxentries; i++) {
        struct xentry *xe = &xentries[i];
        if (!xe->present || xe->mapping != mapping || xe->index < pos || xe->index > end)
            continue;
        if (!best || xe->index < best->index)
            best = xe;
    }
    return best;
}
static struct xentry *xentry_covering(uint64_t mapping, uint64_t index)
{
    struct xentry *best = NULL;
    for (uint32_t i = 0; i < nxentries; i++) {
        struct xentry *xe = &xentries[i];
        uint64_t base, nr;
        if (!xe->present || xe->mapping != mapping || IS_VALUE(xe->entry))
            continue;
        base = rd64((void *)(uintptr_t)xe->entry, FOLIO_INDEX_OFF);
        nr = folio_nr_pages_h((void *)(uintptr_t)xe->entry);
        if (index < base || index >= base + nr)
            continue;
        if (!best || base < best->index)
            best = xe;
    }
    return best;
}

/* ---- batch helpers ------------------------------------------------------- */

static uint32_t batch_count(const void *batch)
{
    return rd8(batch, 0);
}
static uint64_t batch_entry(const void *batch, uint32_t i)
{
    return rd64(batch, 8 + i * 8);
}
static void batch_add(void *batch, uint64_t entry)
{
    uint32_t n = batch_count(batch);
    if (n >= FB_CAPACITY) {
        fprintf(stderr, "batch overflow in host model\n");
        exit(2);
    }
    wr64(batch, 8 + n * 8, entry);
    wr8(batch, 0, (uint8_t)(n + 1));
}
static void batch_reinit(void *batch)
{
    wr8(batch, 0, 0);
    wr8(batch, 1, 0);
    wr8(batch, 2, 0);
}
static void record_batch_entries(const void *batch)
{
    uint32_t n = batch_count(batch);
    for (uint32_t i = 0; i < n; i++) {
        uint64_t e = batch_entry(batch, i);
        record_event(EV_BATCH_ENTRY, i, e, IS_VALUE(e));
    }
}

/* ---- deterministic script knobs ----------------------------------------- */

static int filemap_release_mode;      /* 0 false, 1 true, 2 true+set dirty */
static int mkclean_result;
static int unmap_action;              /* 1 clears mapcount */
static int ttu_action;                /* 1 clears mapcount */
static int wait_wb_action;            /* 1 clear writeback, 2 set dirty, 3 clear dirty, 4 null mapping */
static int invalidate_action;         /* 1 null mapping, 2 mapping2, 3 set dirty, 4 clear dirty */
static int launder_result;
static int launder_action;            /* 1 clear dirty, 2 set dirty, 3 null mapping */
static int remove_mapping_mode = 1;   /* 1 success/remove, 0 failure */
static void *range_unmap_target;
static int inode_lru_seen;

static void clear_mapcount(void *f)
{
    if (testbit(f, PG_HEAD_C))
        wr32(f, FOLIO_LARGE_MAPCOUNT_OFF, (uint32_t)-1);
    else
        wr32(f, FOLIO_MAPCOUNT_OFF, (uint32_t)-1);
}
static void *folio_mapping_h(const void *f)
{
    uint64_t m = rd64(f, FOLIO_MAPPING_OFF);
    if (m & 3UL)
        return NULL;
    return (void *)(uintptr_t)m;
}

/* ---- aops callbacks ------------------------------------------------------ */

static void invalidate_cb(void *folio, size_t off, size_t len)
{
    record_event(EV_AOPS_INVALIDATE, (uint64_t)(uintptr_t)folio, off, len);
    switch (invalidate_action) {
    case 1:
        wrptr(folio, FOLIO_MAPPING_OFF, NULL);
        break;
    case 2:
        wrptr(folio, FOLIO_MAPPING_OFF, mapping2p());
        break;
    case 3:
        setbit(folio, PG_DIRTY_C);
        break;
    case 4:
        clearbit(folio, PG_DIRTY_C);
        break;
    default:
        break;
    }
}
static void free_cb(void *folio)
{
    record_event(EV_AOPS_FREE, (uint64_t)(uintptr_t)folio, 0, 0);
}
static int launder_cb(void *folio)
{
    record_event(EV_AOPS_LAUNDER, (uint64_t)(uintptr_t)folio, (uint64_t)launder_result, 0);
    switch (launder_action) {
    case 1:
        clearbit(folio, PG_DIRTY_C);
        break;
    case 2:
        setbit(folio, PG_DIRTY_C);
        break;
    case 3:
        wrptr(folio, FOLIO_MAPPING_OFF, NULL);
        break;
    default:
        break;
    }
    return launder_result;
}

/* ---- undefined extern symbols supplied to both objects ------------------- */

void workingset_update_node(void *node)
{
    record_event(EV_UPDATE_NODE, node == nodep() ? 1 : (uint64_t)(uintptr_t)node, 0, 0);
}

void *_raw_spin_lock(void *lock)
{
    record_event(EV_SPIN_LOCK, (uint64_t)(uintptr_t)lock, 0, 0);
    return NULL;
}
void *_raw_spin_lock_irq(void *lock)
{
    record_event(EV_SPIN_LOCK_IRQ, (uint64_t)(uintptr_t)lock, 0, 0);
    return NULL;
}
void _raw_spin_unlock(void *lock)
{
    record_event(EV_SPIN_UNLOCK, (uint64_t)(uintptr_t)lock, 0, 0);
}
void _raw_spin_unlock_irq(void *lock)
{
    record_event(EV_SPIN_UNLOCK_IRQ, (uint64_t)(uintptr_t)lock, 0, 0);
}

void *xas_find(void *xas, uint64_t max)
{
    uint64_t xa = rd64(xas, XAS_XA_OFF);
    uint64_t mapping = xa - MAPPING_IPAGES_OFF;
    uint64_t index = rd64(xas, XAS_INDEX_OFF);
    uint64_t node = rd64(xas, XAS_NODE_OFF);
    uint64_t pos = index;
    struct xentry *xe;
    if (node == (uint64_t)(uintptr_t)nodep() || node == XAS_ADVANCE_SENTINEL)
        pos = index + 1;
    record_event(EV_XAS_FIND, index, max, node == (uint64_t)(uintptr_t)nodep() ? 1 : node);
    xe = xentry_next(mapping, pos, max);
    if (!xe) {
        wr64(xas, XAS_NODE_OFF, XAS_RESTART_C);
        record_event(EV_XAS_FIND_RET, 0, 0, 0);
        return NULL;
    }
    wr64(xas, XAS_INDEX_OFF, xe->index);
    wr8(xas, XAS_OFFSET_OFF, (uint8_t)(xe->index & 63));
    if (xe->index < 64)
        wrptr(xas, XAS_NODE_OFF, nodep());
    else
        wr64(xas, XAS_NODE_OFF, XAS_ADVANCE_SENTINEL);
    record_event(EV_XAS_FIND_RET, xe->entry, xe->index, IS_VALUE(xe->entry));
    return (void *)(uintptr_t)xe->entry;
}

void *xas_store(void *xas, void *entry)
{
    uint64_t xa = rd64(xas, XAS_XA_OFF);
    uint64_t mapping = xa - MAPPING_IPAGES_OFF;
    uint64_t index = rd64(xas, XAS_INDEX_OFF);
    uint64_t update = rd64(xas, XAS_UPDATE_OFF);
    uint64_t old = 0;
    for (uint32_t i = 0; i < nxentries; i++) {
        if (xentries[i].present && xentries[i].mapping == mapping && xentries[i].index == index) {
            old = xentries[i].entry;
            if (!entry)
                xentries[i].present = 0;
            else
                xentries[i].entry = (uint64_t)(uintptr_t)entry;
            break;
        }
    }
    if (entry && !old) {
        xentry_add(index, (uint64_t)(uintptr_t)entry, 0);
    }
    record_event(EV_XAS_STORE, index, (uint64_t)(uintptr_t)entry, update != 0);
    sync_mapping_head();
    if (update)
        workingset_update_node(nodep());
    return (void *)(uintptr_t)old;
}

void *find_lock_entries(void *mapping, uint64_t *startp, uint64_t end, void *batch, uint64_t *indices)
{
    uint64_t start_in = *startp;
    uint64_t pos = start_in;
    uint32_t initial = batch_count(batch);
    record_event(EV_FIND_LOCK, start_in, end, initial);
    while (batch_count(batch) < FB_CAPACITY) {
        struct xentry *xe = xentry_next((uint64_t)(uintptr_t)mapping, pos, end);
        bool accept = false;
        uint64_t base = 0, nr = 1;
        if (!xe)
            break;
        pos = xe->index + 1;
        if (IS_VALUE(xe->entry)) {
            nr = 1ULL << xe->order;
            base = xe->index & ~(nr - 1);
            if (base < start_in)
                continue;
            if (base + nr - 1 > end)
                break;
            accept = true;
        } else {
            void *f = (void *)(uintptr_t)xe->entry;
            nr = folio_nr_pages_h(f);
            base = rd64(f, FOLIO_INDEX_OFF);
            if (base >= start_in && base + nr - 1 <= end &&
                !testbit(f, PG_LOCKED_C) && !testbit(f, PG_WRITEBACK_C) &&
                rd64(f, FOLIO_MAPPING_OFF) == (uint64_t)(uintptr_t)mapping) {
                accept = true;
                folio_ref_add_h(f, 1);
                setbit(f, PG_LOCKED_C);
            }
        }
        if (!accept)
            continue;
        *startp = base + nr;
        indices[batch_count(batch)] = xe->index;
        batch_add(batch, xe->entry);
    }
    record_batch_entries(batch);
    record_event(EV_FIND_LOCK_RET, batch_count(batch), *startp, initial);
    return (void *)(uintptr_t)(uint64_t)batch_count(batch);
}

void *find_get_entries(void *mapping, uint64_t *startp, uint64_t end, void *batch, uint64_t *indices)
{
    uint64_t start_in = *startp;
    uint64_t pos = start_in;
    uint32_t initial = batch_count(batch);
    uint32_t added = 0;
    record_event(EV_FIND_GET, start_in, end, initial);
    while (batch_count(batch) < FB_CAPACITY) {
        struct xentry *xe = xentry_next((uint64_t)(uintptr_t)mapping, pos, end);
        if (!xe)
            break;
        pos = xe->index + 1;
        indices[batch_count(batch)] = xe->index;
        batch_add(batch, xe->entry);
        added++;
        if (!IS_VALUE(xe->entry))
            folio_ref_add_h((void *)(uintptr_t)xe->entry, 1);
    }
    if (added) {
        uint32_t last = batch_count(batch) - 1;
        uint64_t e = batch_entry(batch, last);
        uint64_t nr;
        if (IS_VALUE(e))
            nr = 1ULL << xentries[last].order; /* overwritten below by scanning order */
        else
            nr = folio_nr_pages_h((void *)(uintptr_t)e);
        if (IS_VALUE(e)) {
            uint32_t order = 0;
            for (uint32_t i = 0; i < nxentries; i++)
                if (xentries[i].present && xentries[i].entry == e && xentries[i].index == indices[last])
                    order = xentries[i].order;
            nr = 1ULL << order;
        }
        *startp = (indices[last] + nr) & ~(nr - 1);
    }
    record_batch_entries(batch);
    record_event(EV_FIND_GET_RET, batch_count(batch), *startp, initial);
    return (void *)(uintptr_t)(uint64_t)batch_count(batch);
}

void delete_from_page_cache_batch(void *mapping, void *batch)
{
    uint32_t n = batch_count(batch);
    record_event(EV_DELETE_BATCH, (uint64_t)(uintptr_t)mapping, n, 0);
    record_batch_entries(batch);
    for (uint32_t i = 0; i < n; i++) {
        uint64_t e = batch_entry(batch, i);
        void *f;
        if (IS_VALUE(e))
            continue;
        f = (void *)(uintptr_t)e;
        wrptr(f, FOLIO_MAPPING_OFF, NULL);
        xentry_remove_entry((uint64_t)(uintptr_t)mapping, e);
        if (rd64(aopsp(), AOPS_FREE_FOLIO_OFF))
            free_cb(f);
        folio_ref_add_h(f, -(int32_t)folio_nr_pages_h(f));
    }
}

int filemap_release_folio(void *folio, uint32_t gfp)
{
    record_event(EV_FILEMAP_RELEASE, (uint64_t)(uintptr_t)folio, gfp, (uint64_t)filemap_release_mode);
    if (filemap_release_mode == 2)
        setbit(folio, PG_DIRTY_C);
    return filemap_release_mode != 0;
}

void unmap_mapping_folio(void *folio)
{
    record_event(EV_UNMAP_FOLIO, (uint64_t)(uintptr_t)folio, unmap_action, 0);
    if (unmap_action == 1)
        clear_mapcount(folio);
}

void try_to_unmap(void *folio, int flags)
{
    record_event(EV_TRY_UNMAP, (uint64_t)(uintptr_t)folio, (uint32_t)flags, ttu_action);
    if (ttu_action == 1)
        clear_mapcount(folio);
}

int folio_mkclean(void *folio)
{
    record_event(EV_MKCLEAN, (uint64_t)(uintptr_t)folio, (uint64_t)mkclean_result, 0);
    return mkclean_result;
}

void deactivate_file_folio(void *folio)
{
    record_event(EV_DEACTIVATE, (uint64_t)(uintptr_t)folio, 0, 0);
}

void *__filemap_get_folio_mpol(void *mapping, uint64_t index, uint32_t fgp, uint32_t gfp, void *policy)
{
    struct xentry *xe;
    void *ret = (void *)(uintptr_t)(uint64_t)-ENOENT_C;
    (void)fgp; (void)gfp; (void)policy;
    record_event(EV_FILEMAP_GET, (uint64_t)(uintptr_t)mapping, index, fgp);
    xe = xentry_covering((uint64_t)(uintptr_t)mapping, index);
    if (xe) {
        void *f = (void *)(uintptr_t)xe->entry;
        if (rd64(f, FOLIO_MAPPING_OFF) == (uint64_t)(uintptr_t)mapping) {
            folio_ref_add_h(f, 1);
            setbit(f, PG_LOCKED_C);
            ret = f;
        }
    }
    record_event(EV_FILEMAP_GET_RET, (uint64_t)(uintptr_t)ret, 0, 0);
    return ret;
}

void filemap_remove_folio(void *folio)
{
    uint64_t mapping = rd64(folio, FOLIO_MAPPING_OFF);
    uint64_t entry = (uint64_t)(uintptr_t)folio;
    record_event(EV_REMOVE_FOLIO, entry, mapping, 0);
    wrptr(folio, FOLIO_MAPPING_OFF, NULL);
    xentry_remove_entry(mapping, entry);
    if (rd64(aopsp(), AOPS_FREE_FOLIO_OFF))
        free_cb(folio);
    folio_ref_add_h(folio, -(int32_t)folio_nr_pages_h(folio));
}

void __filemap_remove_folio(void *folio, void *shadow)
{
    uint64_t mapping = rd64(folio, FOLIO_MAPPING_OFF);
    uint64_t entry = (uint64_t)(uintptr_t)folio;
    record_event(EV_REMOVE_FOLIO_INNER, entry, mapping, (uint64_t)(uintptr_t)shadow);
    wrptr(folio, FOLIO_MAPPING_OFF, NULL);
    xentry_remove_entry(mapping, entry);
}

void __folio_batch_release(void *batch)
{
    uint32_t n = batch_count(batch);
    record_event(EV_BATCH_RELEASE, n, 0, 0);
    record_batch_entries(batch);
    for (uint32_t i = 0; i < n; i++) {
        uint64_t e = batch_entry(batch, i);
        if (!IS_VALUE(e))
            folio_ref_add_h((void *)(uintptr_t)e, -1);
    }
    batch_reinit(batch);
}

void folio_batch_remove_exceptionals(void *batch)
{
    uint32_t n = batch_count(batch);
    uint32_t out = 0;
    record_event(EV_BATCH_REMOVE_EXC, n, 0, 0);
    for (uint32_t i = 0; i < n; i++) {
        uint64_t e = batch_entry(batch, i);
        if (!IS_VALUE(e)) {
            wr64(batch, 8 + out * 8, e);
            out++;
        }
    }
    wr8(batch, 0, (uint8_t)out);
}

void __folio_cancel_dirty(void *folio)
{
    record_event(EV_CANCEL_DIRTY, (uint64_t)(uintptr_t)folio, 0, 0);
    clearbit(folio, PG_DIRTY_C);
}

void __folio_lock(void *folio)
{
    record_event(EV_LOCK_SLOW, (uint64_t)(uintptr_t)folio, 0, 0);
}

void folio_mark_dirty(void *folio)
{
    record_event(EV_MARK_DIRTY, (uint64_t)(uintptr_t)folio, 0, 0);
    setbit(folio, PG_DIRTY_C);
}

void __folio_put(void *folio)
{
    record_event(EV_FINAL_PUT, (uint64_t)(uintptr_t)folio, 0, 0);
}

void folio_unlock(void *folio)
{
    record_event(EV_UNLOCK, (uint64_t)(uintptr_t)folio, rd64(folio, FOLIO_FLAGS_OFF), 0);
    clearbit(folio, PG_LOCKED_C);
}

void folio_wait_writeback(void *folio)
{
    record_event(EV_WAIT_WB, (uint64_t)(uintptr_t)folio, rd64(folio, FOLIO_FLAGS_OFF), wait_wb_action);
    switch (wait_wb_action) {
    case 1: clearbit(folio, PG_WRITEBACK_C); break;
    case 2: setbit(folio, PG_DIRTY_C); break;
    case 3: clearbit(folio, PG_DIRTY_C); break;
    case 4: wrptr(folio, FOLIO_MAPPING_OFF, NULL); break;
    default: break;
    }
}

void inode_lru_list_add(void *inode)
{
    inode_lru_seen++;
    record_event(EV_INODE_LRU, (uint64_t)(uintptr_t)inode, (uint64_t)inode_lru_seen, 0);
}

long remove_mapping(void *mapping, void *folio)
{
    long ret = remove_mapping_mode ? (long)folio_nr_pages_h(folio) : 0;
    record_event(EV_REMOVE_MAPPING, (uint64_t)(uintptr_t)mapping, (uint64_t)(uintptr_t)folio, (uint64_t)ret);
    if (ret) {
        wrptr(folio, FOLIO_MAPPING_OFF, NULL);
        xentry_remove_entry((uint64_t)(uintptr_t)mapping, (uint64_t)(uintptr_t)folio);
    }
    return ret;
}

void unmap_mapping_pages(void *mapping, uint64_t start, uint64_t nr, bool even_cows)
{
    record_event(EV_UNMAP_PAGES, (uint64_t)(uintptr_t)mapping, start, nr | ((uint64_t)even_cows << 63));
    if (range_unmap_target) {
        uint64_t m = rd64(range_unmap_target, FOLIO_MAPPING_OFF);
        xentry_remove_entry(m, (uint64_t)(uintptr_t)range_unmap_target);
        wrptr(range_unmap_target, FOLIO_MAPPING_OFF, NULL);
        range_unmap_target = NULL;
    }
}

void unmap_mapping_range(void *mapping, uint64_t holebegin, uint64_t holelen, int even_cows)
{
    record_event(EV_UNMAP_RANGE, (uint64_t)(uintptr_t)mapping, holebegin, holelen | ((uint64_t)even_cows << 63));
}

void *folio_mapping(const void *folio)
{
    void *m = folio_mapping_h(folio);
    record_event(EV_FOLIO_MAPPING, (uint64_t)(uintptr_t)folio, (uint64_t)(uintptr_t)m, rd64(folio, FOLIO_MAPPING_OFF));
    return m;
}

/* ---- object entry points -------------------------------------------------- */

#define DECLARE_PAIR(ret, name, args) extern ret name args; extern ret oracle_##name args
DECLARE_PAIR(void, folio_invalidate, (void *folio, size_t offset, size_t length));
DECLARE_PAIR(int, truncate_inode_folio, (void *mapping, void *folio));
DECLARE_PAIR(int, generic_error_remove_folio, (void *mapping, void *folio));
DECLARE_PAIR(bool, truncate_inode_partial_folio, (void *folio, int64_t start, int64_t end));
DECLARE_PAIR(long, mapping_evict_folio, (void *mapping, void *folio));
DECLARE_PAIR(void, truncate_inode_pages_range, (void *mapping, int64_t lstart, uint64_t lend));
DECLARE_PAIR(void, truncate_inode_pages, (void *mapping, int64_t lstart));
DECLARE_PAIR(void, truncate_inode_pages_final, (void *mapping));
DECLARE_PAIR(unsigned long, mapping_try_invalidate, (void *mapping, uint64_t start, uint64_t end, uint64_t *nr_failed));
DECLARE_PAIR(unsigned long, invalidate_mapping_pages, (void *mapping, uint64_t start, uint64_t end));
DECLARE_PAIR(int, folio_unmap_invalidate, (void *mapping, void *folio, uint32_t gfp));
DECLARE_PAIR(int, invalidate_inode_pages2_range, (void *mapping, uint64_t start, uint64_t end));
DECLARE_PAIR(int, invalidate_inode_pages2, (void *mapping));
DECLARE_PAIR(void, truncate_pagecache, (void *inode, int64_t newsize));
DECLARE_PAIR(void, truncate_setsize, (void *inode, int64_t newsize));
DECLARE_PAIR(void, pagecache_isize_extended, (void *inode, int64_t from, int64_t to));
DECLARE_PAIR(void, truncate_pagecache_range, (void *inode, int64_t lstart, int64_t lend));

/* ---- controlled environment setup/capture -------------------------------- */

static void make_folio(unsigned int slot, uint64_t index, uint32_t order, int32_t refs,
                       int32_t mapcount, uint64_t flags, void *mapping)
{
    void *f = fp(slot);
    if (slot >= MAX_FOLIOS) {
        fprintf(stderr, "bad folio slot\n");
        exit(2);
    }
    folio_used[slot] = true;
    wr64(f, FOLIO_FLAGS_OFF, flags);
    wrptr(f, FOLIO_MAPPING_OFF, mapping);
    wr64(f, FOLIO_INDEX_OFF, index);
    wr32(f, FOLIO_MAPCOUNT_OFF, (uint32_t)mapcount);
    wr32(f, FOLIO_REFCOUNT_OFF, (uint32_t)refs);
    wr8(f, FOLIO_LARGE_ORDER_OFF, (uint8_t)order);
    wr32(f, FOLIO_LARGE_MAPCOUNT_OFF, (uint32_t)mapcount);
    size_t bytes = (size_t)PAGE_SIZE_C << order;
    if (bytes > CONTENT_STRIDE)
        bytes = CONTENT_STRIDE;
    for (size_t i = 0; i < bytes; i++)
        ((volatile unsigned char *)cp(slot))[i] = (unsigned char)(0x40 + slot * 3 + (i * 131u >> 4));
}
static void add_folio_xentry(unsigned int slot, uint64_t xindex)
{
    xentry_add(xindex, (uint64_t)(uintptr_t)fp(slot), 0);
}
static void set_aops(bool invalidate, bool freef, bool launder)
{
    wr64(aopsp(), AOPS_INVALIDATE_OFF, invalidate ? (uint64_t)(uintptr_t)invalidate_cb : 0);
    wr64(aopsp(), AOPS_FREE_FOLIO_OFF, freef ? (uint64_t)(uintptr_t)free_cb : 0);
    wr64(aopsp(), AOPS_LAUNDER_OFF, launder ? (uint64_t)(uintptr_t)launder_cb : 0);
}
static void base_env(void)
{
    hz(mapping_store, sizeof(mapping_store));
    hz(mapping2_store, sizeof(mapping2_store));
    hz(inode_store, sizeof(inode_store));
    hz(aops_store, sizeof(aops_store));
    hz(xa_node_store, sizeof(xa_node_store));
    hz(folio_meta, sizeof(folio_meta));
    hz(folio_content, sizeof(folio_content));
    memset(folio_used, 0, sizeof(folio_used));
    memset(xentries, 0, sizeof(xentries));
    nxentries = 0;
    head_override_active = false;
    head_override_bits = 0;
    filemap_release_mode = 1;
    mkclean_result = 0;
    unmap_action = 0;
    ttu_action = 0;
    wait_wb_action = 0;
    invalidate_action = 0;
    launder_result = 0;
    launder_action = 0;
    remove_mapping_mode = 1;
    range_unmap_target = NULL;
    inode_lru_seen = 0;
    event_count = 0;
    event_overflow = 0;
    vmemmap_base = (uint64_t)(uintptr_t)folio_meta;
    page_offset_base = (uint64_t)(uintptr_t)folio_content;

    wrptr(mappingp(), MAPPING_HOST_OFF, inodep());
    wrptr(mapping2p(), MAPPING_HOST_OFF, inodep());
    wrptr(inodep(), INODE_MAPPING_OFF, mappingp());
    wrptr(mappingp(), MAPPING_AOPS_OFF, aopsp());
    wrptr(mapping2p(), MAPPING_AOPS_OFF, aopsp());
    wr32(inodep(), INODE_MODE_OFF, 0x81a4);
    wr64(inodep(), INODE_SIZE_OFF, 8192);
    wr8(inodep(), INODE_BLKBITS_OFF, 9);
    sync_mapping_head();
}
static uint64_t content_hash(unsigned int slot)
{
    uint64_t h = 1469598103934665603ULL;
    size_t bytes = (size_t)PAGE_SIZE_C << rd8(fp(slot), FOLIO_LARGE_ORDER_OFF);
    if (!testbit(fp(slot), PG_HEAD_C))
        bytes = PAGE_SIZE_C;
    if (bytes > CONTENT_STRIDE)
        bytes = CONTENT_STRIDE;
    for (size_t i = 0; i < bytes; i++) {
        h ^= ((volatile unsigned char *)cp(slot))[i];
        h *= 1099511628211ULL;
    }
    return h;
}
static void capture_result(struct result *out)
{
    memset(out, 0, sizeof(*out));
    for (uint32_t i = 0; i < case_prefix_count; i++)
        putv(out, case_prefix[i]);
    putv(out, (int64_t)case_prefix_overflow);
    putv(out, (int64_t)event_count);
    putv(out, (int64_t)event_overflow);
    for (uint32_t i = 0; i < event_count && i < MAX_EVENTS; i++) {
        putv(out, events[i].code);
        putv(out, (int64_t)events[i].a);
        putv(out, (int64_t)events[i].b);
        putv(out, (int64_t)events[i].c);
    }
    putv(out, (int64_t)rd64(mappingp(), MAPPING_FLAGS_OFF));
    putv(out, (int64_t)rd64(mappingp(), MAPPING_XA_HEAD_OFF));
    putv(out, (int64_t)rd64(mappingp(), MAPPING_NRPAGES_OFF));
    putv(out, (int64_t)rd64(mapping2p(), MAPPING_FLAGS_OFF));
    putv(out, (int64_t)rd32(inodep(), INODE_MODE_OFF));
    putv(out, (int64_t)rd64(inodep(), INODE_SIZE_OFF));
    putv(out, inode_lru_seen);
    for (unsigned int s = 0; s < MAX_FOLIOS; s++) {
        if (!folio_used[s])
            continue;
        void *f = fp(s);
        putv(out, s);
        putv(out, (int64_t)rd64(f, FOLIO_FLAGS_OFF));
        putv(out, (int64_t)rd64(f, FOLIO_MAPPING_OFF));
        putv(out, (int64_t)rd64(f, FOLIO_INDEX_OFF));
        putv(out, (int32_t)rd32(f, FOLIO_MAPCOUNT_OFF));
        putv(out, folio_ref_h(f));
        putv(out, rd8(f, FOLIO_LARGE_ORDER_OFF));
        putv(out, (int32_t)rd32(f, FOLIO_LARGE_MAPCOUNT_OFF));
        putv(out, (int64_t)content_hash(s));
    }
    uint32_t present = 0;
    for (uint32_t i = 0; i < nxentries; i++)
        if (xentries[i].present)
            present++;
    putv(out, present);
    for (uint32_t i = 0; i < nxentries; i++) {
        if (!xentries[i].present)
            continue;
        putv(out, (int64_t)xentries[i].index);
        putv(out, (int64_t)xentries[i].entry);
        putv(out, xentries[i].order);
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
            fprintf(stderr, "FAIL %s value[%u]: oracle=%lld rust=%lld\n",
                    name, i, (long long)a->values[i], (long long)b->values[i]);
            break;
        }
    }
    if (!same) {
        failures++;
        fprintf(stderr, "FAIL %s counts oracle=%u rust=%u overflow=%u/%u\n",
                name, a->nr_values, b->nr_values, a->overflow, b->overflow);
        uint32_t limit = a->nr_values < b->nr_values ? a->nr_values : b->nr_values;
        if (limit > 96) limit = 96;
        for (uint32_t i = 0; i < limit; i += 4) {
            fprintf(stderr, "  [%u] O:", i);
            for (uint32_t j = i; j < i + 4 && j < a->nr_values && j < limit; j++)
                fprintf(stderr, " %lld", (long long)a->values[j]);
            fprintf(stderr, " R:");
            for (uint32_t j = i; j < i + 4 && j < b->nr_values && j < limit; j++)
                fprintf(stderr, " %lld", (long long)b->values[j]);
            fprintf(stderr, "\n");
        }
    }
}
typedef void (*case_fn)(int impl);
static void run_pair(case_fn fn, const char *name)
{
    static struct result oracle_res, rust_res;
    base_env();
    case_prefix_count = 0;
    case_prefix_overflow = 0;
    fn(0);
    capture_result(&oracle_res);

    base_env();
    case_prefix_count = 0;
    case_prefix_overflow = 0;
    fn(1);
    capture_result(&rust_res);
    compare_results(&oracle_res, &rust_res, name);
}

/* ---- test cases ------------------------------------------------------------ */

static void case_invalidate_null(int impl)
{
    make_folio(0, 0, 0, 2, -1, 0, mappingp());
    if (impl == 0) oracle_folio_invalidate(fp(0), 17, 109); else folio_invalidate(fp(0), 17, 109);
}
static void case_invalidate_ranges(int impl)
{
    set_aops(true, false, false);
    make_folio(0, 0, 0, 2, -1, 0, mappingp());
    if (impl == 0) {
        oracle_folio_invalidate(fp(0), 0, 4096);
        oracle_folio_invalidate(fp(0), 0, 0);
        oracle_folio_invalidate(fp(0), 511, 1537);
        oracle_folio_invalidate(fp(0), 4095, 1);
    } else {
        folio_invalidate(fp(0), 0, 4096);
        folio_invalidate(fp(0), 0, 0);
        folio_invalidate(fp(0), 511, 1537);
        folio_invalidate(fp(0), 4095, 1);
    }
}
static void case_truncate_inode_folio_fullpath(int impl)
{
    int r;
    set_aops(true, true, false);
    filemap_release_mode = 1;
    make_folio(0, 3, 0, 2, 0, (1ULL << PG_DIRTY_C) | (1ULL << PG_PRIVATE_C), mappingp());
    add_folio_xentry(0, 3);
    if (impl == 0) r = oracle_truncate_inode_folio(mappingp(), fp(0)); else r = truncate_inode_folio(mappingp(), fp(0));
    outv(r);
}
static void case_truncate_inode_folio_mismatch(int impl)
{
    int r;
    set_aops(true, true, false);
    make_folio(0, 3, 0, 2, 0, 1ULL << PG_DIRTY_C, mapping2p());
    if (impl == 0) r = oracle_truncate_inode_folio(mappingp(), fp(0)); else r = truncate_inode_folio(mappingp(), fp(0));
    outv(r);
}
static void case_generic_error_remove_modes(int impl)
{
    int r0, r1, r2;
    set_aops(true, true, false);
    make_folio(0, 1, 0, 2, -1, 0, mappingp());
    add_folio_xentry(0, 1);
    if (impl == 0) {
        r0 = oracle_generic_error_remove_folio(NULL, fp(0));
        wr32(inodep(), INODE_MODE_OFF, 0x41a4);
        r1 = oracle_generic_error_remove_folio(mappingp(), fp(0));
        wr32(inodep(), INODE_MODE_OFF, 0x81a4);
        r2 = oracle_generic_error_remove_folio(mappingp(), fp(0));
    } else {
        r0 = generic_error_remove_folio(NULL, fp(0));
        wr32(inodep(), INODE_MODE_OFF, 0x41a4);
        r1 = generic_error_remove_folio(mappingp(), fp(0));
        wr32(inodep(), INODE_MODE_OFF, 0x81a4);
        r2 = generic_error_remove_folio(mappingp(), fp(0));
    }
    outv(r0); outv(r1); outv(r2);
}
static void case_partial_small_middle(int impl)
{
    bool r;
    set_aops(true, false, false);
    make_folio(0, 0, 0, 2, -1, 1ULL << PG_PRIVATE2_C, mappingp());
    if (impl == 0) r = oracle_truncate_inode_partial_folio(fp(0), 100, 199); else r = truncate_inode_partial_folio(fp(0), 100, 199);
    outv(r);
}
static void case_partial_small_inaccessible(int impl)
{
    bool r;
    set_aops(true, false, false);
    wr64(mappingp(), MAPPING_FLAGS_OFF, 1ULL << AS_INACCESSIBLE_C);
    make_folio(0, 0, 0, 2, -1, 1ULL << PG_PRIVATE_C, mappingp());
    if (impl == 0) r = oracle_truncate_inode_partial_folio(fp(0), 100, 199); else r = truncate_inode_partial_folio(fp(0), 100, 199);
    outv(r);
}
static void case_partial_large_clean(int impl)
{
    bool r;
    set_aops(true, true, false);
    ttu_action = 1;
    make_folio(0, 0, 1, 4, 0, 1ULL << PG_HEAD_C, mappingp());
    add_folio_xentry(0, 0);
    if (impl == 0) r = oracle_truncate_inode_partial_folio(fp(0), 1000, 1999); else r = truncate_inode_partial_folio(fp(0), 1000, 1999);
    outv(r);
}
static void case_partial_large_dirty(int impl)
{
    bool r;
    set_aops(true, true, false);
    ttu_action = 1;
    make_folio(0, 0, 1, 4, 0, (1ULL << PG_HEAD_C) | (1ULL << PG_DIRTY_C), mappingp());
    add_folio_xentry(0, 0);
    if (impl == 0) r = oracle_truncate_inode_partial_folio(fp(0), 1000, 1999); else r = truncate_inode_partial_folio(fp(0), 1000, 1999);
    outv(r);
}
static void case_partial_mapping_transition(int impl)
{
    bool r;
    set_aops(true, true, false);
    ttu_action = 1;
    invalidate_action = 2;
    make_folio(0, 0, 1, 4, 0, (1ULL << PG_HEAD_C) | (1ULL << PG_PRIVATE_C), mappingp());
    add_folio_xentry(0, 0);
    if (impl == 0) r = oracle_truncate_inode_partial_folio(fp(0), 1000, 1999); else r = truncate_inode_partial_folio(fp(0), 1000, 1999);
    outv(r);
}
static void case_partial_offsets_matrix(int impl)
{
    bool r[4];
    set_aops(true, false, false);
    for (unsigned int s = 0; s < 4; s++)
        make_folio(s, s * 2, 1, 4, 0, (1ULL << PG_HEAD_C) | (1ULL << PG_PRIVATE_C), mappingp());
    if (impl == 0) {
        r[0] = oracle_truncate_inode_partial_folio(fp(0), 0, 0);
        r[1] = oracle_truncate_inode_partial_folio(fp(1), 8191, 8191);
        r[2] = oracle_truncate_inode_partial_folio(fp(2), 16384, 16384);
        r[3] = oracle_truncate_inode_partial_folio(fp(3), 49152, 53247);
    } else {
        r[0] = truncate_inode_partial_folio(fp(0), 0, 0);
        r[1] = truncate_inode_partial_folio(fp(1), 8191, 8191);
        r[2] = truncate_inode_partial_folio(fp(2), 16384, 16384);
        r[3] = truncate_inode_partial_folio(fp(3), 49152, 53247);
    }
    for (int i = 0; i < 4; i++) outv(r[i]);
}
static void case_evict_ref_matrix(int impl)
{
    long r[8];
    filemap_release_mode = 1;
    make_folio(0, 0, 0, 2, -1, 0, mappingp());
    make_folio(1, 1, 0, 3, -1, 0, mappingp());
    make_folio(2, 2, 1, 3, -1, 1ULL << PG_HEAD_C, mappingp());
    make_folio(3, 4, 0, 3, -1, 1ULL << PG_PRIVATE_C, mappingp());
    make_folio(4, 5, 0, 2, -1, 1ULL << PG_DIRTY_C, mappingp());
    make_folio(5, 6, 0, 2, -1, 1ULL << PG_WRITEBACK_C, mappingp());
    make_folio(6, 7, 0, 2, -1, 0, mappingp());
    make_folio(7, 8, 0, 2, -1, 0, mappingp());
    for (unsigned int i = 0; i < 8; i++) add_folio_xentry(i, i);
    if (impl == 0) {
        r[0] = oracle_mapping_evict_folio(mappingp(), fp(0));
        r[1] = oracle_mapping_evict_folio(mappingp(), fp(1));
        r[2] = oracle_mapping_evict_folio(mappingp(), fp(2));
        r[3] = oracle_mapping_evict_folio(mappingp(), fp(3));
        r[4] = oracle_mapping_evict_folio(mappingp(), fp(4));
        r[5] = oracle_mapping_evict_folio(mappingp(), fp(5));
        filemap_release_mode = 0;
        r[6] = oracle_mapping_evict_folio(mappingp(), fp(6));
        filemap_release_mode = 1;
        r[7] = oracle_mapping_evict_folio(NULL, fp(7));
    } else {
        r[0] = mapping_evict_folio(mappingp(), fp(0));
        r[1] = mapping_evict_folio(mappingp(), fp(1));
        r[2] = mapping_evict_folio(mappingp(), fp(2));
        r[3] = mapping_evict_folio(mappingp(), fp(3));
        r[4] = mapping_evict_folio(mappingp(), fp(4));
        r[5] = mapping_evict_folio(mappingp(), fp(5));
        filemap_release_mode = 0;
        r[6] = mapping_evict_folio(mappingp(), fp(6));
        filemap_release_mode = 1;
        r[7] = mapping_evict_folio(NULL, fp(7));
    }
    for (int i = 0; i < 8; i++) outv(r[i]);
}

static void setup_entries_simple(void)
{
    set_aops(true, true, false);
    for (unsigned int i = 0; i < 3; i++) {
        make_folio(i, i, 0, 2, -1, 0, mappingp());
        add_folio_xentry(i, i);
    }
}
static void case_truncate_range_simple(int impl)
{
    setup_entries_simple();
    if (impl == 0) oracle_truncate_inode_pages_range(mappingp(), 0, 3 * 4096UL - 1);
    else truncate_inode_pages_range(mappingp(), 0, 3 * 4096UL - 1);
}
static void case_truncate_range_exceptional_low(int impl)
{
    set_aops(true, true, false);
    make_folio(1, 1, 0, 2, -1, 0, mappingp());
    xentry_add(0, VALUE_ENTRY(1), 0);
    xentry_add(1, (uint64_t)(uintptr_t)fp(1), 0);
    xentry_add(2, VALUE_ENTRY(2), 0);
    xentry_add(4, VALUE_ENTRY(3), 0);
    if (impl == 0) oracle_truncate_inode_pages_range(mappingp(), 0, 5 * 4096UL - 1);
    else truncate_inode_pages_range(mappingp(), 0, 5 * 4096UL - 1);
}
static void case_truncate_range_exceptional_high(int impl)
{
    set_aops(true, true, false);
    make_folio(1, 71, 0, 2, -1, 0, mappingp());
    xentry_add(70, VALUE_ENTRY(1), 0);
    xentry_add(71, (uint64_t)(uintptr_t)fp(1), 0);
    xentry_add(130, VALUE_ENTRY(2), 0);
    if (impl == 0) oracle_truncate_inode_pages_range(mappingp(), 0, 131 * 4096UL - 1);
    else truncate_inode_pages_range(mappingp(), 0, 131 * 4096UL - 1);
}
static void case_truncate_range_batch31(int impl)
{
    set_aops(true, true, false);
    for (unsigned int i = 0; i < 35; i++) {
        uint64_t flags = 0;
        if ((i % 5) == 0) flags |= 1ULL << PG_DIRTY_C;
        make_folio(i, i, 0, 2, -1, flags, mappingp());
        add_folio_xentry(i, i);
    }
    if (impl == 0) oracle_truncate_inode_pages_range(mappingp(), 0, 35 * 4096UL - 1);
    else truncate_inode_pages_range(mappingp(), 0, 35 * 4096UL - 1);
}
static void case_truncate_range_partial_pages(int impl)
{
    set_aops(true, true, false);
    make_folio(0, 0, 0, 2, -1, 1ULL << PG_PRIVATE_C, mappingp());
    make_folio(1, 1, 0, 2, -1, 1ULL << PG_PRIVATE2_C, mappingp());
    add_folio_xentry(0, 0);
    add_folio_xentry(1, 1);
    if (impl == 0) oracle_truncate_inode_pages_range(mappingp(), 100, 5000);
    else truncate_inode_pages_range(mappingp(), 100, 5000);
}
static void case_truncate_range_large_partial(int impl)
{
    set_aops(true, true, false);
    ttu_action = 1;
    make_folio(0, 0, 1, 4, 0, (1ULL << PG_HEAD_C) | (1ULL << PG_PRIVATE_C), mappingp());
    add_folio_xentry(0, 0);
    if (impl == 0) oracle_truncate_inode_pages_range(mappingp(), 100, 5000);
    else truncate_inode_pages_range(mappingp(), 100, 5000);
}
static void case_truncate_final(int impl)
{
    setup_entries_simple();
    if (impl == 0) oracle_truncate_inode_pages_final(mappingp());
    else truncate_inode_pages_final(mappingp());
}
static void case_truncate_final_empty(int impl)
{
    if (impl == 0) oracle_truncate_inode_pages_final(mappingp());
    else truncate_inode_pages_final(mappingp());
}

static void case_mapping_try_mixed(int impl)
{
    static uint64_t failed;
    unsigned long r;
    failed = 0;
    set_aops(true, true, false);
    filemap_release_mode = 1;
    make_folio(0, 0, 0, 2, -1, 0, mappingp());
    make_folio(1, 1, 0, 3, -1, 0, mappingp());
    make_folio(2, 2, 0, 2, -1, 1ULL << PG_DIRTY_C, mappingp());
    add_folio_xentry(0, 0);
    add_folio_xentry(1, 1);
    add_folio_xentry(2, 2);
    xentry_add(3, VALUE_ENTRY(9), 0);
    if (impl == 0) r = oracle_mapping_try_invalidate(mappingp(), 0, 10, &failed);
    else r = mapping_try_invalidate(mappingp(), 0, 10, &failed);
    outv((int64_t)r);
    outv((int64_t)failed);
}
static void case_invalidate_mapping_pages_export(int impl)
{
    unsigned long r;
    set_aops(true, true, false);
    make_folio(0, 0, 0, 2, -1, 0, mappingp());
    add_folio_xentry(0, 0);
    xentry_add(1, VALUE_ENTRY(4), 0);
    if (impl == 0) r = oracle_invalidate_mapping_pages(mappingp(), 0, 5);
    else r = invalidate_mapping_pages(mappingp(), 0, 5);
    outv((int64_t)r);
}

static void setup_unmap_success(unsigned int slot, uint64_t flags, int32_t mapcount)
{
    set_aops(false, true, true);
    filemap_release_mode = 1;
    make_folio(slot, 0, 0, 2, mapcount, flags | (1ULL << PG_LOCKED_C), mappingp());
    add_folio_xentry(slot, 0);
}
static void call_unmap(int impl, unsigned int slot, int64_t *r)
{
    if (impl == 0) *r = oracle_folio_unmap_invalidate(mappingp(), fp(slot), 0xcc0);
    else *r = folio_unmap_invalidate(mappingp(), fp(slot), 0xcc0);
}
static void case_unmap_invalidate_success(int impl)
{
    int64_t r;
    setup_unmap_success(0, 0, -1);
    call_unmap(impl, 0, &r);
    outv(r);
}
static void case_unmap_invalidate_mapped(int impl)
{
    int64_t r;
    unmap_action = 1;
    setup_unmap_success(0, 0, 0);
    call_unmap(impl, 0, &r);
    outv(r);
}
static void case_unmap_invalidate_launder_success(int impl)
{
    int64_t r;
    launder_action = 1;
    setup_unmap_success(0, 1ULL << PG_DIRTY_C, -1);
    call_unmap(impl, 0, &r);
    outv(r);
}
static void case_unmap_invalidate_launder_busy(int impl)
{
    int64_t r;
    launder_result = -5;
    setup_unmap_success(0, 1ULL << PG_DIRTY_C, -1);
    call_unmap(impl, 0, &r);
    outv(r);
}
static void case_unmap_invalidate_dirty_after_release(int impl)
{
    int64_t r;
    filemap_release_mode = 2;
    setup_unmap_success(0, 0, -1);
    call_unmap(impl, 0, &r);
    outv(r);
}
static void case_unmap_invalidate_release_fail(int impl)
{
    int64_t r;
    filemap_release_mode = 0;
    setup_unmap_success(0, 0, -1);
    call_unmap(impl, 0, &r);
    outv(r);
}
static void case_unmap_invalidate_mapping_mismatch(int impl)
{
    int64_t r;
    setup_unmap_success(0, 0, -1);
    wrptr(fp(0), FOLIO_MAPPING_OFF, mapping2p());
    call_unmap(impl, 0, &r);
    outv(r);
}

static void case_invalidate_pages2_simple(int impl)
{
    int r;
    unmap_action = 1;
    set_aops(false, true, true);
    make_folio(0, 0, 0, 2, 0, 0, mappingp());
    make_folio(1, 1, 0, 2, -1, 0, mappingp());
    add_folio_xentry(0, 0);
    add_folio_xentry(1, 1);
    if (impl == 0) r = oracle_invalidate_inode_pages2_range(mappingp(), 0, 3);
    else r = invalidate_inode_pages2_range(mappingp(), 0, 3);
    outv(r);
}
static void case_invalidate_pages2_replacement(int impl)
{
    int r;
    unmap_action = 1;
    set_aops(false, true, true);
    make_folio(0, 0, 0, 2, 0, 0, mappingp());
    make_folio(1, 1, 0, 2, -1, 0, mappingp());
    add_folio_xentry(0, 0);
    add_folio_xentry(1, 1);
    range_unmap_target = fp(0);
    if (impl == 0) r = oracle_invalidate_inode_pages2_range(mappingp(), 0, 3);
    else r = invalidate_inode_pages2_range(mappingp(), 0, 3);
    outv(r);
}
static void case_invalidate_pages2_busy(int impl)
{
    int r;
    filemap_release_mode = 0;
    set_aops(false, true, true);
    make_folio(0, 0, 0, 2, -1, 0, mappingp());
    make_folio(1, 1, 0, 2, -1, 0, mappingp());
    add_folio_xentry(0, 0);
    add_folio_xentry(1, 1);
    if (impl == 0) r = oracle_invalidate_inode_pages2_range(mappingp(), 0, 3);
    else r = invalidate_inode_pages2_range(mappingp(), 0, 3);
    outv(r);
}
static void case_invalidate_pages2_exceptional(int impl)
{
    int r;
    set_aops(false, true, true);
    make_folio(0, 0, 0, 2, -1, 0, mappingp());
    xentry_add(0, (uint64_t)(uintptr_t)fp(0), 0);
    xentry_add(1, VALUE_ENTRY(5), 0);
    xentry_add(2, VALUE_ENTRY(6), 0);
    if (impl == 0) r = oracle_invalidate_inode_pages2(mappingp());
    else r = invalidate_inode_pages2(mappingp());
    outv(r);
}

static void case_isize_dirty_zero(int impl)
{
    set_aops(false, false, false);
    mkclean_result = 1;
    make_folio(0, 0, 0, 2, -1, 1ULL << PG_DIRTY_C, mappingp());
    add_folio_xentry(0, 0);
    if (impl == 0) oracle_pagecache_isize_extended(inodep(), 513, 2000);
    else pagecache_isize_extended(inodep(), 513, 2000);
}
static void case_isize_clean_mkclean(int impl)
{
    set_aops(false, false, false);
    mkclean_result = 1;
    make_folio(0, 0, 0, 2, -1, 0, mappingp());
    add_folio_xentry(0, 0);
    if (impl == 0) oracle_pagecache_isize_extended(inodep(), 513, 2000);
    else pagecache_isize_extended(inodep(), 513, 2000);
}
static void case_isize_not_cached(int impl)
{
    xentry_add(5, VALUE_ENTRY(1), 0);
    if (impl == 0) oracle_pagecache_isize_extended(inodep(), 513, 2000);
    else pagecache_isize_extended(inodep(), 513, 2000);
}
static void case_isize_early_returns(int impl)
{
    make_folio(0, 0, 0, 2, -1, 1ULL << PG_DIRTY_C, mappingp());
    add_folio_xentry(0, 0);
    if (impl == 0) {
        oracle_pagecache_isize_extended(inodep(), 2000, 2000);
        wr8(inodep(), INODE_BLKBITS_OFF, 12);
        oracle_pagecache_isize_extended(inodep(), 513, 2000);
        wr8(inodep(), INODE_BLKBITS_OFF, 9);
        oracle_pagecache_isize_extended(inodep(), 512, 1024);
    } else {
        pagecache_isize_extended(inodep(), 2000, 2000);
        wr8(inodep(), INODE_BLKBITS_OFF, 12);
        pagecache_isize_extended(inodep(), 513, 2000);
        wr8(inodep(), INODE_BLKBITS_OFF, 9);
        pagecache_isize_extended(inodep(), 512, 1024);
    }
}
static void case_truncate_pagecache_call(int impl)
{
    setup_entries_simple();
    if (impl == 0) oracle_truncate_pagecache(inodep(), 100);
    else truncate_pagecache(inodep(), 100);
}
static void case_truncate_setsize_grow(int impl)
{
    mkclean_result = 1;
    wr64(inodep(), INODE_SIZE_OFF, 513);
    make_folio(0, 0, 0, 2, -1, 1ULL << PG_DIRTY_C, mappingp());
    add_folio_xentry(0, 0);
    if (impl == 0) oracle_truncate_setsize(inodep(), 2000);
    else truncate_setsize(inodep(), 2000);
}
static void case_truncate_setsize_shrink(int impl)
{
    wr64(inodep(), INODE_SIZE_OFF, 8192);
    setup_entries_simple();
    wr64(inodep(), INODE_SIZE_OFF, 8192);
    if (impl == 0) oracle_truncate_setsize(inodep(), 1000);
    else truncate_setsize(inodep(), 1000);
}
static void case_truncate_pagecache_range_call(int impl)
{
    setup_entries_simple();
    if (impl == 0) oracle_truncate_pagecache_range(inodep(), 100, 5000);
    else truncate_pagecache_range(inodep(), 100, 5000);
}
static void case_truncate_pagecache_range_no_unmap(int impl)
{
    setup_entries_simple();
    if (impl == 0) oracle_truncate_pagecache_range(inodep(), 1, 4094);
    else truncate_pagecache_range(inodep(), 1, 4094);
}

static void case_truncate_range_negative_lstart(int impl)
{
    set_aops(true, true, false);
    make_folio(0, 0, 0, 2, -1, 1ULL << PG_PRIVATE_C, mappingp());
    add_folio_xentry(0, 0);
    if (impl == 0) oracle_truncate_inode_pages_range(mappingp(), -1, 0);
    else truncate_inode_pages_range(mappingp(), -1, 0);
}
static void case_partial_large_order2_crosspage(int impl)
{
    bool r;
    set_aops(true, true, false);
    ttu_action = 1;
    make_folio(2, 4, 2, 6, 0, (1ULL << PG_HEAD_C) | (1ULL << PG_PRIVATE2_C), mappingp());
    add_folio_xentry(2, 4);
    if (impl == 0) r = oracle_truncate_inode_partial_folio(fp(2), 16384 + 4095, 16384 + 8193);
    else r = truncate_inode_partial_folio(fp(2), 16384 + 4095, 16384 + 8193);
    outv(r);
}
static void case_partial_writeback_sets_dirty(int impl)
{
    bool r;
    set_aops(true, true, false);
    ttu_action = 1;
    wait_wb_action = 2;
    make_folio(0, 0, 1, 4, 0, (1ULL << PG_HEAD_C) | (1ULL << PG_WRITEBACK_C), mappingp());
    add_folio_xentry(0, 0);
    if (impl == 0) r = oracle_truncate_inode_partial_folio(fp(0), 1000, 1999);
    else r = truncate_inode_partial_folio(fp(0), 1000, 1999);
    outv(r);
}
static void case_invalidate_pages2_wait_dirty_launder(int impl)
{
    int r;
    wait_wb_action = 2;
    launder_action = 1;
    set_aops(false, true, true);
    filemap_release_mode = 1;
    make_folio(0, 0, 0, 2, -1, 0, mappingp());
    add_folio_xentry(0, 0);
    if (impl == 0) r = oracle_invalidate_inode_pages2_range(mappingp(), 0, 1);
    else r = invalidate_inode_pages2_range(mappingp(), 0, 1);
    outv(r);
}
static void case_unmap_invalidate_internal_head(int impl)
{
    int64_t r;
    setup_unmap_success(0, 0, -1);
    head_override_active = true;
    head_override_bits = ((uint64_t)(uintptr_t)nodep()) | 2UL;
    sync_mapping_head();
    call_unmap(impl, 0, &r);
    outv(r);
}
static void case_unmap_invalidate_value_head(int impl)
{
    int64_t r;
    setup_unmap_success(0, 0, -1);
    head_override_active = true;
    head_override_bits = VALUE_ENTRY(77);
    sync_mapping_head();
    call_unmap(impl, 0, &r);
    outv(r);
}
static void case_truncate_range_end_boundaries(int impl)
{
    set_aops(true, true, false);
    for (unsigned int i = 0; i < 2; i++) {
        make_folio(i, i, 0, 2, -1, 1ULL << PG_PRIVATE_C, mappingp());
        add_folio_xentry(i, i);
    }
    if (impl == 0) {
        oracle_truncate_inode_pages_range(mappingp(), 0, 4095);
        oracle_truncate_inode_pages_range(mappingp(), 0, 4096);
    } else {
        truncate_inode_pages_range(mappingp(), 0, 4095);
        truncate_inode_pages_range(mappingp(), 0, 4096);
    }
}
static void case_truncate_range_large_full(int impl)
{
    set_aops(true, true, false);
    make_folio(0, 0, 1, 4, -1, 1ULL << PG_HEAD_C, mappingp());
    add_folio_xentry(0, 0);
    if (impl == 0) oracle_truncate_inode_pages_range(mappingp(), 0, 8191);
    else truncate_inode_pages_range(mappingp(), 0, 8191);
}
static void case_truncate_range_order1_values(int impl)
{
    set_aops(true, true, false);
    make_folio(0, 2, 0, 2, -1, 0, mappingp());
    xentry_add(0, VALUE_ENTRY(21), 1);
    xentry_add(2, (uint64_t)(uintptr_t)fp(0), 0);
    xentry_add(4, VALUE_ENTRY(22), 1);
    if (impl == 0) oracle_truncate_inode_pages_range(mappingp(), 0, 5 * 4096UL - 1);
    else truncate_inode_pages_range(mappingp(), 0, 5 * 4096UL - 1);
}
static void case_isize_blkbits_matrix(int impl)
{
    mkclean_result = 1;
    make_folio(0, 0, 0, 2, -1, 1ULL << PG_DIRTY_C, mappingp());
    add_folio_xentry(0, 0);
    if (impl == 0) {
        wr8(inodep(), INODE_BLKBITS_OFF, 10);
        oracle_pagecache_isize_extended(inodep(), 513, 2000);
        setbit(fp(0), PG_DIRTY_C);
        wr8(inodep(), INODE_BLKBITS_OFF, 11);
        oracle_pagecache_isize_extended(inodep(), 1025, 3000);
        setbit(fp(0), PG_DIRTY_C);
        wr8(inodep(), INODE_BLKBITS_OFF, 10);
        oracle_pagecache_isize_extended(inodep(), 1024, 2000);
    } else {
        wr8(inodep(), INODE_BLKBITS_OFF, 10);
        pagecache_isize_extended(inodep(), 513, 2000);
        setbit(fp(0), PG_DIRTY_C);
        wr8(inodep(), INODE_BLKBITS_OFF, 11);
        pagecache_isize_extended(inodep(), 1025, 3000);
        setbit(fp(0), PG_DIRTY_C);
        wr8(inodep(), INODE_BLKBITS_OFF, 10);
        pagecache_isize_extended(inodep(), 1024, 2000);
    }
}

struct testcase { const char *name; case_fn fn; };
static const struct testcase tests[] = {
    { "invalidate_null", case_invalidate_null },
    { "invalidate_ranges", case_invalidate_ranges },
    { "truncate_inode_folio_fullpath", case_truncate_inode_folio_fullpath },
    { "truncate_inode_folio_mismatch", case_truncate_inode_folio_mismatch },
    { "generic_error_remove_modes", case_generic_error_remove_modes },
    { "partial_small_middle", case_partial_small_middle },
    { "partial_small_inaccessible", case_partial_small_inaccessible },
    { "partial_large_clean", case_partial_large_clean },
    { "partial_large_dirty", case_partial_large_dirty },
    { "partial_mapping_transition", case_partial_mapping_transition },
    { "partial_offsets_matrix", case_partial_offsets_matrix },
    { "evict_ref_matrix", case_evict_ref_matrix },
    { "truncate_range_simple", case_truncate_range_simple },
    { "truncate_range_exceptional_low", case_truncate_range_exceptional_low },
    { "truncate_range_exceptional_high", case_truncate_range_exceptional_high },
    { "truncate_range_batch31", case_truncate_range_batch31 },
    { "truncate_range_partial_pages", case_truncate_range_partial_pages },
    { "truncate_range_large_partial", case_truncate_range_large_partial },
    { "truncate_final", case_truncate_final },
    { "truncate_final_empty", case_truncate_final_empty },
    { "mapping_try_mixed", case_mapping_try_mixed },
    { "invalidate_mapping_pages_export", case_invalidate_mapping_pages_export },
    { "unmap_invalidate_success", case_unmap_invalidate_success },
    { "unmap_invalidate_mapped", case_unmap_invalidate_mapped },
    { "unmap_invalidate_launder_success", case_unmap_invalidate_launder_success },
    { "unmap_invalidate_launder_busy", case_unmap_invalidate_launder_busy },
    { "unmap_invalidate_dirty_after_release", case_unmap_invalidate_dirty_after_release },
    { "unmap_invalidate_release_fail", case_unmap_invalidate_release_fail },
    { "unmap_invalidate_mapping_mismatch", case_unmap_invalidate_mapping_mismatch },
    { "invalidate_pages2_simple", case_invalidate_pages2_simple },
    { "invalidate_pages2_replacement", case_invalidate_pages2_replacement },
    { "invalidate_pages2_busy", case_invalidate_pages2_busy },
    { "invalidate_pages2_exceptional", case_invalidate_pages2_exceptional },
    { "isize_dirty_zero", case_isize_dirty_zero },
    { "isize_clean_mkclean", case_isize_clean_mkclean },
    { "isize_not_cached", case_isize_not_cached },
    { "isize_early_returns", case_isize_early_returns },
    { "truncate_pagecache_call", case_truncate_pagecache_call },
    { "truncate_setsize_grow", case_truncate_setsize_grow },
    { "truncate_setsize_shrink", case_truncate_setsize_shrink },
    { "truncate_pagecache_range_call", case_truncate_pagecache_range_call },
    { "truncate_pagecache_range_no_unmap", case_truncate_pagecache_range_no_unmap },
    { "truncate_range_negative_lstart", case_truncate_range_negative_lstart },
    { "partial_large_order2_crosspage", case_partial_large_order2_crosspage },
    { "partial_writeback_sets_dirty", case_partial_writeback_sets_dirty },
    { "invalidate_pages2_wait_dirty_launder", case_invalidate_pages2_wait_dirty_launder },
    { "unmap_invalidate_internal_head", case_unmap_invalidate_internal_head },
    { "unmap_invalidate_value_head", case_unmap_invalidate_value_head },
    { "truncate_range_end_boundaries", case_truncate_range_end_boundaries },
    { "truncate_range_large_full", case_truncate_range_large_full },
    { "truncate_range_order1_values", case_truncate_range_order1_values },
    { "isize_blkbits_matrix", case_isize_blkbits_matrix },
};

int main(void)
{
    for (size_t i = 0; i < sizeof(tests) / sizeof(tests[0]); i++)
        run_pair(tests[i].fn, tests[i].name);
    printf("truncate-differential cases=%zu checks=%llu failures=%llu\n",
           sizeof(tests) / sizeof(tests[0]),
           (unsigned long long)checks, (unsigned long long)failures);
    return failures ? 1 : 0;
}
