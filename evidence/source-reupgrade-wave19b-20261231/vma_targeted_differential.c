// SPDX-License-Identifier: GPL-2.0-only
/* Host-only targeted differential harness for mm/vma.
 *
 * Executes exact machine code from the renamed GCC oracle object and the
 * genuine Rust object.  The harness covers exported helper/batch behavior
 * that can be driven faithfully without fabricating the whole core-mm
 * execution environment: unlink_file_vma_batch_* and the dirty/write-notify
 * classifiers.  It records semantic event labels and final memory hashes;
 * raw object addresses are never part of the compared transcript.
 * Validation-only tooling: neither the harness nor renamed oracle copies
 * participates in the kernel build.
 */
#define _GNU_SOURCE
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define ARRAY_SIZE(x) (sizeof(x) / sizeof((x)[0]))

#define OFF_VMA_START 0x00UL
#define OFF_VMA_VM_MM 0x10UL
#define OFF_VMA_FLAGS 0x20UL
#define OFF_VMA_LOCK_SEQ 0x28UL
#define OFF_VMA_ANON_CHAIN 0x30UL
#define OFF_VMA_ANON_PGOFF_LO 0x2cUL
#define OFF_VMA_ANON_VMA 0x40UL
#define OFF_VMA_REFCNT 0x80UL
#define OFF_VMA_ANON_PGOFF_HI 0x84UL
#define OFF_MM_LOCK_SEQ 0xc8UL
#define OFF_TASK_TI_FLAGS 0x00UL
#define OFF_TASK_FLAGS 0x2cUL
#define OFF_VMA_VM_OPS 0x48UL
#define OFF_VMA_VM_FILE 0x58UL
#define OFF_FILE_F_MAPPING 0x10UL
#define OFF_MAPPING_WRITECOUNT 0x3cUL
#define OFF_MAPPING_HOST 0x00UL
#define OFF_MAPPING_RWSEM 0x78UL
#define OFF_OPS_WRITEPROTECT 0x50UL
#define OFF_OPS_PAGE_MKWRITE 0x58UL
#define OFF_BDI_CAPABILITIES 0x44UL

#define VM_WRITE (1UL << 1)
#define VM_SHARED (1UL << 3)
#define VM_MAYWRITE (1UL << 5)
#define BDI_CAP_WRITEBACK 1U

#define STORE_SIZE 0x100UL
#define VMA_COUNT 16U
#define FILE_COUNT 4U
#define MAPPING_COUNT 4U
#define OPS_COUNT 4U

static unsigned char vmas[VMA_COUNT][STORE_SIZE] __attribute__((aligned(64)));
static unsigned char files[FILE_COUNT][STORE_SIZE] __attribute__((aligned(64)));
static unsigned char mappings[MAPPING_COUNT][STORE_SIZE] __attribute__((aligned(64)));
static unsigned char inodes[MAPPING_COUNT][STORE_SIZE] __attribute__((aligned(64)));
static unsigned char opses[OPS_COUNT][STORE_SIZE] __attribute__((aligned(64)));
static unsigned char bdi_store[STORE_SIZE] __attribute__((aligned(64)));
static unsigned char batch_store[0x48] __attribute__((aligned(64)));
static unsigned char mm_store[0x200] __attribute__((aligned(64)));
static unsigned char task_store[0x800] __attribute__((aligned(64)));
static unsigned char ti_store[0x100] __attribute__((aligned(64)));

static inline uint64_t rd64(void *base, unsigned long off)
{
    uint64_t v;
    memcpy(&v, (unsigned char *)base + off, sizeof(v));
    return v;
}

static inline uint32_t rd32(void *base, unsigned long off)
{
    uint32_t v;
    memcpy(&v, (unsigned char *)base + off, sizeof(v));
    return v;
}

static inline void wr64(void *base, unsigned long off, uint64_t v)
{
    memcpy((unsigned char *)base + off, &v, sizeof(v));
}

static inline void wr32(void *base, unsigned long off, uint32_t v)
{
    memcpy((unsigned char *)base + off, &v, sizeof(v));
}

/* -------------------------------------------------------------------------
 * Stable semantic event transcript.
 * ------------------------------------------------------------------------- */

#define EVENT_CAP 4096U
#define REPORT_CAP (128U * 1024U)

struct event {
    unsigned int code;
    int64_t a;
    int64_t b;
    int64_t c;
};

enum {
    EV_DOWN_WRITE = 1,
    EV_UP_WRITE = 2,
    EV_RMAP_REMOVE = 3,
    EV_GET_PAGE_PROT = 4,
    EV_INODE_TO_BDI = 5,
    EV_CAP_VM_ENOUGH = 6,
    EV_VM_ENOUGH_MEMORY = 7,
    EV_PERCPU_ADD_BATCH = 8,
    EV_RESET_VMA_SEQCOUNTS = 9,
    EV_VMA_START_WRITE = 10,
    EV_EXCLUDE_READERS_DETACH = 11,
    EV_REFCOUNT_WARN_SATURATE = 12,
};

static struct event events[EVENT_CAP];
static size_t event_count;
static char report[REPORT_CAP];
static size_t report_len;
static uint64_t pgprot_stub_result;
static bool bdi_null_result;
static int cap_vm_enough_memory_result;
static int vm_enough_memory_result;
static unsigned int checks;
static unsigned int failures;
static FILE *oracle_trace_file;
static FILE *rust_trace_file;

static int range_id(void *ptr, unsigned char (*store)[STORE_SIZE], unsigned int count,
                    unsigned int first_label)
{
    uintptr_t p = (uintptr_t)ptr;
    unsigned int i;

    for (i = 0; i < count; i++) {
        uintptr_t lo = (uintptr_t)store[i];
        uintptr_t hi = lo + STORE_SIZE;
        if (p >= lo && p < hi)
            return (int)(first_label + i);
    }
    return -1;
}

static int label_ptr(const void *ptr)
{
    void *p = (void *)ptr;
    int id;

    if (!p)
        return 0;
    id = range_id(p, vmas, VMA_COUNT, 1);
    if (id >= 0)
        return id;
    id = range_id(p, files, FILE_COUNT, 33);
    if (id >= 0)
        return id;
    id = range_id(p, mappings, MAPPING_COUNT, 65);
    if (id >= 0)
        return id;
    id = range_id(p, inodes, MAPPING_COUNT, 81);
    if (id >= 0)
        return id;
    id = range_id(p, opses, OPS_COUNT, 97);
    if (id >= 0)
        return id;
    if ((uintptr_t)p >= (uintptr_t)bdi_store &&
        (uintptr_t)p < (uintptr_t)bdi_store + STORE_SIZE)
        return 120;
    if ((uintptr_t)p >= (uintptr_t)mm_store &&
        (uintptr_t)p < (uintptr_t)mm_store + sizeof(mm_store))
        return 130;
    if ((uintptr_t)p >= (uintptr_t)task_store &&
        (uintptr_t)p < (uintptr_t)task_store + sizeof(task_store))
        return 131;
    if ((uintptr_t)p >= (uintptr_t)ti_store &&
        (uintptr_t)p < (uintptr_t)ti_store + sizeof(ti_store))
        return 132;
    return -1;
}

static void record_event(unsigned int code, int64_t a, int64_t b, int64_t c)
{
    if (event_count < EVENT_CAP) {
        events[event_count].code = code;
        events[event_count].a = a;
        events[event_count].b = b;
        events[event_count].c = c;
    }
    event_count++;
}

static void reportf(const char *fmt, ...)
{
    va_list ap;
    int n;

    if (report_len >= REPORT_CAP)
        return;
    va_start(ap, fmt);
    n = vsnprintf(report + report_len, REPORT_CAP - report_len, fmt, ap);
    va_end(ap);
    if (n < 0)
        return;
    if ((size_t)n >= REPORT_CAP - report_len)
        report_len = REPORT_CAP - 1;
    else
        report_len += (size_t)n;
}

static const char *event_name(unsigned int code)
{
    switch (code) {
    case EV_DOWN_WRITE: return "down_write";
    case EV_UP_WRITE: return "up_write";
    case EV_RMAP_REMOVE: return "rmap_remove";
    case EV_GET_PAGE_PROT: return "get_page_prot";
    case EV_INODE_TO_BDI: return "inode_to_bdi";
    case EV_CAP_VM_ENOUGH: return "cap_vm_enough_memory";
    case EV_VM_ENOUGH_MEMORY: return "__vm_enough_memory";
    case EV_PERCPU_ADD_BATCH: return "percpu_counter_add_batch";
    case EV_RESET_VMA_SEQCOUNTS: return "__mm_reset_vma_seqcounts";
    case EV_VMA_START_WRITE: return "__vma_start_write";
    case EV_EXCLUDE_READERS_DETACH: return "__vma_exclude_readers_for_detach";
    case EV_REFCOUNT_WARN_SATURATE: return "refcount_warn_saturate";
    default: return "unknown";
    }
}

static void append_events_to_report(void)
{
    size_t i;

    reportf("events count=%zu\n", event_count);
    for (i = 0; i < event_count && i < EVENT_CAP; i++) {
        reportf("event[%zu]=%s(%lld,%lld,%lld)\n", i,
                event_name(events[i].code),
                (long long)events[i].a,
                (long long)events[i].b,
                (long long)events[i].c);
    }
}

/* -------------------------------------------------------------------------
 * Execution-environment definitions required to link the complete objects.
 * Only the recording stubs below are exercised by this targeted harness; the
 * generic zero stubs satisfy object-wide relocation closure for untaken
 * translation-unit paths.  They are validation scaffolding, not production
 * substitutes.
 * ------------------------------------------------------------------------- */

uint64_t const_current_task;
uint64_t mmap_min_addr;
uint64_t stack_guard_gap;
unsigned int sysctl_max_map_count;
uint64_t vm_committed_as[4] __attribute__((aligned(64)));
uint64_t vm_committed_as_batch[4] __attribute__((aligned(64)));
uint64_t vma_dummy_vm_ops[16] __attribute__((aligned(64)));

void down_write(void *sem)
{
    record_event(EV_DOWN_WRITE, label_ptr(sem), 0, 0);
}

void up_write(void *sem)
{
    record_event(EV_UP_WRITE, label_ptr(sem), 0, 0);
}

void mapping_rmap_tree_remove(void *vma, void *mapping)
{
    record_event(EV_RMAP_REMOVE, label_ptr(vma), label_ptr(mapping), 0);
}

uint64_t vm_get_page_prot(uint64_t flags)
{
    record_event(EV_GET_PAGE_PROT, (int64_t)(uint32_t)flags,
                 (int64_t)(uint32_t)(flags >> 32), 0);
    return pgprot_stub_result;
}

void *inode_to_bdi(void *inode)
{
    record_event(EV_INODE_TO_BDI, label_ptr(inode), 0, 0);
    return bdi_null_result ? NULL : bdi_store;
}


int cap_vm_enough_memory(void *mm, uint64_t pages)
{
    record_event(EV_CAP_VM_ENOUGH, label_ptr(mm), (int64_t)pages, 0);
    return cap_vm_enough_memory_result;
}

int __vm_enough_memory(void *mm, uint64_t pages, int cap_sys_admin)
{
    record_event(EV_VM_ENOUGH_MEMORY, label_ptr(mm), (int64_t)pages, cap_sys_admin);
    return vm_enough_memory_result;
}

void percpu_counter_add_batch(void *counter, int64_t amount, uint64_t batch)
{
    record_event(EV_PERCPU_ADD_BATCH, (int64_t)(uintptr_t)counter == (int64_t)(uintptr_t)vm_committed_as,
                 amount, (int64_t)batch);
}

void __mm_reset_vma_seqcounts(void *mm)
{
    record_event(EV_RESET_VMA_SEQCOUNTS, label_ptr(mm), 0, 0);
}

void __vma_start_write(void *vma, int type)
{
    record_event(EV_VMA_START_WRITE, label_ptr(vma), type, 0);
}

void __vma_exclude_readers_for_detach(void *vma)
{
    record_event(EV_EXCLUDE_READERS_DETACH, label_ptr(vma), 0, 0);
}

void refcount_warn_saturate(void *ref, int type)
{
    record_event(EV_REFCOUNT_WARN_SATURATE, label_ptr(ref), type, 0);
}

#define STUB_ZERO(name) long name() { return 0; }

STUB_ZERO(anon_rmap_tree_insert)
STUB_ZERO(anon_rmap_tree_remove)
STUB_ZERO(anon_vma_clone)
STUB_ZERO(__anon_vma_prepare)
STUB_ZERO(compat_vma_mmap)
STUB_ZERO(downgrade_write)
STUB_ZERO(down_write_killable)
STUB_ZERO(find_vma_intersection)
STUB_ZERO(find_vma_prev)
STUB_ZERO(fput)
STUB_ZERO(free_pgtables)
STUB_ZERO(get_gate_vma)
STUB_ZERO(mapping_rmap_tree_insert)
STUB_ZERO(mas_destroy)
STUB_ZERO(mas_empty_area)
STUB_ZERO(mas_empty_area_rev)
STUB_ZERO(mas_find)
STUB_ZERO(mas_next_range)
STUB_ZERO(mas_pause)
STUB_ZERO(mas_preallocate)
STUB_ZERO(mas_prev)
STUB_ZERO(mas_prev_range)
STUB_ZERO(mas_store_gfp)
STUB_ZERO(mas_store_prealloc)
STUB_ZERO(mas_walk)
long may_expand_vm() { return 1; }
long mlock_future_ok() { return 1; }
STUB_ZERO(mmap_action_complete)
STUB_ZERO(mmap_action_prepare)
STUB_ZERO(__mt_destroy)
STUB_ZERO(mutex_is_locked)
STUB_ZERO(mutex_lock)
STUB_ZERO(mutex_unlock)
STUB_ZERO(perf_event_mmap)
STUB_ZERO(shmem_zero_setup)
STUB_ZERO(tlb_finish_mmu)
STUB_ZERO(tlb_gather_mmu)
STUB_ZERO(unlink_anon_vmas)
STUB_ZERO(unmap_vmas)
STUB_ZERO(up_read)
STUB_ZERO(vm_area_alloc)
STUB_ZERO(vm_area_dup)
STUB_ZERO(vm_area_free)
STUB_ZERO(vma_set_page_prot)
STUB_ZERO(vm_stat_account)

/* -------------------------------------------------------------------------
 * Fixture helpers and semantic memory hash.
 * ------------------------------------------------------------------------- */

static void reset_world(void)
{
    memset(vmas, 0, sizeof(vmas));
    memset(files, 0, sizeof(files));
    memset(mappings, 0, sizeof(mappings));
    memset(inodes, 0, sizeof(inodes));
    memset(opses, 0, sizeof(opses));
    memset(bdi_store, 0, sizeof(bdi_store));
    memset(batch_store, 0, sizeof(batch_store));
    memset(mm_store, 0, sizeof(mm_store));
    memset(task_store, 0, sizeof(task_store));
    memset(ti_store, 0, sizeof(ti_store));
    memset(events, 0, sizeof(events));
    event_count = 0;
    report_len = 0;
    report[0] = '\0';
    pgprot_stub_result = 0;
    bdi_null_result = false;
    cap_vm_enough_memory_result = 0;
    vm_enough_memory_result = 0;

    for (unsigned int i = 0; i < MAPPING_COUNT; i++) {
        wr64(mappings[i], OFF_MAPPING_HOST, (uint64_t)(uintptr_t)inodes[i]);
        wr32(mappings[i], OFF_MAPPING_WRITECOUNT, 20U + i);
    }
    wr32(bdi_store, OFF_BDI_CAPABILITIES, BDI_CAP_WRITEBACK);
}

static void vma_set_file(unsigned int vma, unsigned int file)
{
    wr64(vmas[vma], OFF_VMA_VM_FILE, (uint64_t)(uintptr_t)files[file]);
}

static void file_set_mapping(unsigned int file, unsigned int mapping)
{
    wr64(files[file], OFF_FILE_F_MAPPING, (uint64_t)(uintptr_t)mappings[mapping]);
}

static void vma_set_flags(unsigned int vma, uint64_t flags)
{
    wr64(vmas[vma], OFF_VMA_FLAGS, flags);
}

static void vma_set_ops(unsigned int vma, unsigned int ops)
{
    wr64(vmas[vma], OFF_VMA_VM_OPS, (uint64_t)(uintptr_t)opses[ops]);
}

static uint64_t fnv1a_update(uint64_t h, const void *data, size_t len)
{
    const unsigned char *p = data;

    for (size_t i = 0; i < len; i++) {
        h ^= p[i];
        h *= 1099511628211ULL;
    }
    return h;
}

static uint64_t semantic_memory_hash(void)
{
    uint64_t h = 1469598103934665603ULL;

    h = fnv1a_update(h, vmas, sizeof(vmas));
    h = fnv1a_update(h, files, sizeof(files));
    h = fnv1a_update(h, mappings, sizeof(mappings));
    h = fnv1a_update(h, batch_store, sizeof(batch_store));
    h = fnv1a_update(h, mm_store, sizeof(mm_store));
    h = fnv1a_update(h, task_store, sizeof(task_store));
    h = fnv1a_update(h, ti_store, sizeof(ti_store));
    return h;
}

static void append_batch_state(void)
{
    uint32_t count = rd32(batch_store, 0);

    reportf("batch count=%u entries=", count);
    for (unsigned int i = 0; i < 8; i++) {
        void *entry = (void *)(uintptr_t)rd64(batch_store, 8 + i * 8);
        reportf("%s%d", i ? "," : "", label_ptr(entry));
    }
    reportf("\nwritecounts=");
    for (unsigned int i = 0; i < MAPPING_COUNT; i++)
        reportf("%s%u", i ? "," : "", rd32(mappings[i], OFF_MAPPING_WRITECOUNT));
    reportf("\nmemhash=%016llx\n", (unsigned long long)semantic_memory_hash());
}


/* -------------------------------------------------------------------------
 * Exposed oracle-local helper differential tests.  The host linker script
 * globalizes and renames these otherwise-local exact-name symbols in host-only
 * object copies.  This tests the real machine code for small arithmetic,
 * bit-packing, wrapper, sequence-count, and refcount edge behavior without
 * reimplementing it in the harness.
 * ------------------------------------------------------------------------- */

extern uint64_t oracle_unit_linear_anon_page_index(void *vma, uint64_t address);
extern bool oracle_unit_vma_is_fork_child(void *vma);
extern bool oracle_unit_is_shared_maywrite(void *flags);
extern bool oracle_unit_vma_is_shared_writable(void *vma);
extern bool oracle_unit_vma_fs_can_writeback(void *vma);
extern bool oracle_unit_test_ti_thread_flag(void *ti, int bit);
extern bool oracle_unit_signal_pending(void *task);
extern int oracle_unit_security_vm_enough_memory_mm(void *mm, uint64_t pages);
extern void oracle_unit_vm_unacct_memory(uint64_t pages);
extern void oracle_unit_vma_end_write_all(void *mm);
extern void oracle_unit_vma_start_write(void *vma);
extern void oracle_unit_vma_mark_detached(void *vma);

extern uint64_t rust_unit_linear_anon_page_index(void *vma, uint64_t address);
extern bool rust_unit_vma_is_fork_child(void *vma);
extern bool rust_unit_is_shared_maywrite(void *flags);
extern bool rust_unit_vma_is_shared_writable(void *vma);
extern bool rust_unit_vma_fs_can_writeback(void *vma);
extern bool rust_unit_test_ti_thread_flag(void *ti, int bit);
extern bool rust_unit_signal_pending(void *task);
extern int rust_unit_security_vm_enough_memory_mm(void *mm, uint64_t pages);
extern void rust_unit_vm_unacct_memory(uint64_t pages);
extern void rust_unit_vma_end_write_all(void *mm);
extern void rust_unit_vma_start_write(void *vma);
extern void rust_unit_vma_mark_detached(void *vma);

enum unit_op {
    U_LINEAR_INDEX = 1,
    U_FORK_CHILD = 2,
    U_SHARED_MAYWRITE = 3,
    U_SHARED_WRITABLE = 4,
    U_FS_WRITEBACK = 5,
    U_TI_FLAG = 6,
    U_SIGNAL_PENDING = 7,
    U_SECURITY_VM = 8,
    U_UNACCT_MEMORY = 9,
    U_END_WRITE_ALL = 10,
    U_START_WRITE = 11,
    U_MARK_DETACHED = 12,
};

static const char *unit_op_name(unsigned int op)
{
    switch (op) {
    case U_LINEAR_INDEX: return "linear-index";
    case U_FORK_CHILD: return "fork-child";
    case U_SHARED_MAYWRITE: return "shared-maywrite";
    case U_SHARED_WRITABLE: return "shared-writable";
    case U_FS_WRITEBACK: return "fs-writeback";
    case U_TI_FLAG: return "ti-flag";
    case U_SIGNAL_PENDING: return "signal-pending";
    case U_SECURITY_VM: return "security-vm";
    case U_UNACCT_MEMORY: return "unacct-memory";
    case U_END_WRITE_ALL: return "end-write-all";
    case U_START_WRITE: return "start-write";
    case U_MARK_DETACHED: return "mark-detached";
    default: return "unknown-unit";
    }
}

static void run_unit_case(bool oracle, unsigned int op, uint64_t x, uint64_t y, uint64_t z)
{
    uint64_t ret64 = 0;
    bool retbool = false;
    int retint = 0;

    reset_world();
    reportf("unit=%s x=%llx y=%llx z=%llx\n", unit_op_name(op),
            (unsigned long long)x, (unsigned long long)y, (unsigned long long)z);

    switch (op) {
    case U_LINEAR_INDEX:
        wr64(vmas[0], OFF_VMA_START, x);
        wr32(vmas[0], OFF_VMA_ANON_PGOFF_LO, (uint32_t)z);
        wr32(vmas[0], OFF_VMA_ANON_PGOFF_HI, (uint32_t)(z >> 32));
        ret64 = oracle ? oracle_unit_linear_anon_page_index(vmas[0], y)
                       : rust_unit_linear_anon_page_index(vmas[0], y);
        reportf("ret=%llx\n", (unsigned long long)ret64);
        break;
    case U_FORK_CHILD: {
        void *vma = NULL;
        if (x != 0) {
            vma = vmas[0];
            if (x >= 2)
                wr64(vmas[0], OFF_VMA_ANON_VMA, (uint64_t)(uintptr_t)mappings[0]);
            uint64_t head = (uint64_t)(uintptr_t)(vmas[0] + OFF_VMA_ANON_CHAIN);
            uint64_t next = head;
            uint64_t prev = head;
            if (x == 3) {
                next = prev = (uint64_t)(uintptr_t)(vmas[1] + OFF_VMA_ANON_CHAIN);
            } else if (x == 4) {
                next = (uint64_t)(uintptr_t)(vmas[1] + OFF_VMA_ANON_CHAIN);
                prev = (uint64_t)(uintptr_t)(vmas[2] + OFF_VMA_ANON_CHAIN);
            }
            wr64(vmas[0], OFF_VMA_ANON_CHAIN, next);
            wr64(vmas[0], OFF_VMA_ANON_CHAIN + 8, prev);
        }
        retbool = oracle ? oracle_unit_vma_is_fork_child(vma)
                         : rust_unit_vma_is_fork_child(vma);
        reportf("ret=%u\n", retbool ? 1U : 0U);
        break;
    }
    case U_SHARED_MAYWRITE:
        wr64(ti_store, 0, x);
        retbool = oracle ? oracle_unit_is_shared_maywrite(ti_store)
                         : rust_unit_is_shared_maywrite(ti_store);
        reportf("ret=%u\n", retbool ? 1U : 0U);
        break;
    case U_SHARED_WRITABLE:
        vma_set_flags(0, x);
        retbool = oracle ? oracle_unit_vma_is_shared_writable(vmas[0])
                         : rust_unit_vma_is_shared_writable(vmas[0]);
        reportf("ret=%u\n", retbool ? 1U : 0U);
        break;
    case U_FS_WRITEBACK:
        if (x & 1)
            vma_set_file(0, 0);
        if (x & 2)
            file_set_mapping(0, 0);
        if (!(x & 4))
            wr64(mappings[0], OFF_MAPPING_HOST, 0);
        if (!(x & 8))
            wr32(bdi_store, OFF_BDI_CAPABILITIES, 0);
        retbool = oracle ? oracle_unit_vma_fs_can_writeback(vmas[0])
                         : rust_unit_vma_fs_can_writeback(vmas[0]);
        reportf("ret=%u\n", retbool ? 1U : 0U);
        break;
    case U_TI_FLAG:
        wr64(ti_store, OFF_TASK_TI_FLAGS, x);
        retbool = oracle ? oracle_unit_test_ti_thread_flag(ti_store, (int)y)
                         : rust_unit_test_ti_thread_flag(ti_store, (int)y);
        reportf("ret=%u\n", retbool ? 1U : 0U);
        break;
    case U_SIGNAL_PENDING:
        wr64(task_store, OFF_TASK_TI_FLAGS, x);
        wr32(task_store, OFF_TASK_FLAGS, (uint32_t)y);
        retbool = oracle ? oracle_unit_signal_pending(task_store)
                         : rust_unit_signal_pending(task_store);
        reportf("ret=%u\n", retbool ? 1U : 0U);
        break;
    case U_SECURITY_VM:
        cap_vm_enough_memory_result = (int)x;
        vm_enough_memory_result = (int)y;
        retint = oracle ? oracle_unit_security_vm_enough_memory_mm(mm_store, z)
                        : rust_unit_security_vm_enough_memory_mm(mm_store, z);
        reportf("ret=%d\n", retint);
        break;
    case U_UNACCT_MEMORY:
        if (oracle)
            oracle_unit_vm_unacct_memory(x);
        else
            rust_unit_vm_unacct_memory(x);
        break;
    case U_END_WRITE_ALL:
        wr32(mm_store, OFF_MM_LOCK_SEQ, (uint32_t)x);
        if (oracle)
            oracle_unit_vma_end_write_all(mm_store);
        else
            rust_unit_vma_end_write_all(mm_store);
        reportf("lock_seq=%u\n", rd32(mm_store, OFF_MM_LOCK_SEQ));
        break;
    case U_START_WRITE:
        wr32(mm_store, OFF_MM_LOCK_SEQ, (uint32_t)x);
        wr64(vmas[0], OFF_VMA_VM_MM, (uint64_t)(uintptr_t)mm_store);
        wr32(vmas[0], OFF_VMA_LOCK_SEQ, (uint32_t)y);
        if (oracle)
            oracle_unit_vma_start_write(vmas[0]);
        else
            rust_unit_vma_start_write(vmas[0]);
        reportf("lock_seq=%u\n", rd32(vmas[0], OFF_VMA_LOCK_SEQ));
        break;
    case U_MARK_DETACHED:
        wr32(vmas[0], OFF_VMA_REFCNT, (uint32_t)x);
        if (oracle)
            oracle_unit_vma_mark_detached(vmas[0]);
        else
            rust_unit_vma_mark_detached(vmas[0]);
        reportf("refcnt=%u\n", rd32(vmas[0], OFF_VMA_REFCNT));
        break;
    default:
        abort();
    }

    reportf("memhash=%016llx\n", (unsigned long long)semantic_memory_hash());
    append_events_to_report();
}

static void compare_reports(const char *name, const char *oracle_report,
                            const char *rust_report);

static void compare_unit(unsigned int op, unsigned int case_no,
                         uint64_t x, uint64_t y, uint64_t z)
{
    char oracle_report[REPORT_CAP];
    char rust_report[REPORT_CAP];
    char name[96];

    run_unit_case(true, op, x, y, z);
    memcpy(oracle_report, report, report_len + 1);
    run_unit_case(false, op, x, y, z);
    memcpy(rust_report, report, report_len + 1);
    snprintf(name, sizeof(name), "%s%u", unit_op_name(op), case_no);
    compare_reports(name, oracle_report, rust_report);
}

/* Oracle renamed entry points. */
extern void oracle_unlink_file_vma_batch_init(void *vb);
extern void oracle_unlink_file_vma_batch_add(void *vb, void *vma);
extern void oracle_unlink_file_vma_batch_final(void *vb);
extern bool oracle_vma_needs_dirty_tracking(void *vma);
extern bool oracle_vma_wants_writenotify(void *vma, uint64_t pgprot);

/* Rust entry points. */
extern void unlink_file_vma_batch_init(void *vb);
extern void unlink_file_vma_batch_add(void *vb, void *vma);
extern void unlink_file_vma_batch_final(void *vb);
extern bool vma_needs_dirty_tracking(void *vma);
extern bool vma_wants_writenotify(void *vma, uint64_t pgprot);

typedef void (*batch_init_fn)(void *);
typedef void (*batch_add_fn)(void *, void *);
typedef void (*batch_final_fn)(void *);
typedef bool (*dirty_fn)(void *);
typedef bool (*writenotify_fn)(void *, uint64_t);

static void batch_ops(bool oracle, batch_init_fn *init, batch_add_fn *add, batch_final_fn *final)
{
    if (oracle) {
        *init = oracle_unlink_file_vma_batch_init;
        *add = oracle_unlink_file_vma_batch_add;
        *final = oracle_unlink_file_vma_batch_final;
    } else {
        *init = unlink_file_vma_batch_init;
        *add = unlink_file_vma_batch_add;
        *final = unlink_file_vma_batch_final;
    }
}

static void setup_file_vma(unsigned int vma, unsigned int file, unsigned int mapping,
                           uint64_t flags)
{
    vma_set_file(vma, file);
    file_set_mapping(file, mapping);
    vma_set_flags(vma, flags);
}

static void run_batch_scenario(bool oracle, unsigned int scenario)
{
    batch_init_fn init;
    batch_add_fn add;
    batch_final_fn final;

    reset_world();
    batch_ops(oracle, &init, &add, &final);
    reportf("scenario=batch%u\n", scenario);

    for (unsigned int i = 0; i < 12; i++)
        setup_file_vma(i, i % FILE_COUNT, (i / FILE_COUNT) % MAPPING_COUNT,
                       (i & 1) ? (VM_SHARED | VM_MAYWRITE) : VM_SHARED);

    memset(batch_store, 0xa5, sizeof(batch_store));
    init(batch_store);

    switch (scenario) {
    case 0:
        final(batch_store);
        break;
    case 1:
        /* Anonymous adds are ignored entirely. */
        memset(vmas[0], 0, STORE_SIZE);
        add(batch_store, vmas[0]);
        append_batch_state();
        final(batch_store);
        break;
    case 2:
        /* Three VMAs in one file batch flush only at final. */
        for (unsigned int i = 0; i < 3; i++) {
            setup_file_vma(i, 0, 0, (i == 1) ? (VM_SHARED | VM_MAYWRITE) : VM_SHARED);
            add(batch_store, vmas[i]);
        }
        final(batch_store);
        break;
    case 3:
        /* A different file flushes the existing batch before insertion. */
        setup_file_vma(0, 0, 0, VM_SHARED | VM_MAYWRITE);
        setup_file_vma(1, 1, 1, VM_SHARED);
        setup_file_vma(2, 1, 1, VM_SHARED | VM_MAYWRITE);
        add(batch_store, vmas[0]);
        add(batch_store, vmas[1]);
        add(batch_store, vmas[2]);
        final(batch_store);
        break;
    case 4:
        /* Eight entries fill the fixed batch; the ninth forces a flush. */
        for (unsigned int i = 0; i < 9; i++) {
            setup_file_vma(i, 0, 0, VM_SHARED | VM_MAYWRITE);
            add(batch_store, vmas[i]);
        }
        final(batch_store);
        break;
    case 5:
        /* Anonymous VMAs do not perturb file-batch grouping. */
        setup_file_vma(0, 0, 0, VM_SHARED | VM_MAYWRITE);
        setup_file_vma(1, 0, 0, VM_SHARED);
        add(batch_store, vmas[0]);
        memset(vmas[10], 0, STORE_SIZE); /* vm_file remains NULL */
        add(batch_store, vmas[10]);
        add(batch_store, vmas[1]);
        final(batch_store);
        break;
    default:
        abort();
    }

    append_batch_state();
    append_events_to_report();
}

static void setup_notify_vma(uint64_t flags, int ops_index, bool writeprotect,
                             bool page_mkwrite, unsigned int mapping_index)
{
    memset(vmas[0], 0, STORE_SIZE);
    vma_set_flags(0, flags);
    if (ops_index >= 0) {
        memset(opses[ops_index], 0, STORE_SIZE);
        wr64(opses[ops_index], OFF_OPS_WRITEPROTECT, writeprotect ? 1 : 0);
        wr64(opses[ops_index], OFF_OPS_PAGE_MKWRITE, page_mkwrite ? 1 : 0);
        vma_set_ops(0, (unsigned int)ops_index);
    }
    vma_set_file(0, 0);
    file_set_mapping(0, mapping_index);
}

static void run_dirty_case(bool oracle, unsigned int case_no, uint64_t flags,
                           int ops_index, bool writeprotect, bool page_mkwrite,
                           bool bdi_capable, bool bdi_null)
{
    dirty_fn fn = oracle ? oracle_vma_needs_dirty_tracking : vma_needs_dirty_tracking;
    bool ret;

    reset_world();
    bdi_null_result = bdi_null;
    if (!bdi_capable)
        wr32(bdi_store, OFF_BDI_CAPABILITIES, 0);
    setup_notify_vma(flags, ops_index, writeprotect, page_mkwrite, 0);
    ret = fn(vmas[0]);
    reportf("scenario=dirty%u ret=%d bdi_cap=%u\n", case_no,
            ret, rd32(bdi_store, OFF_BDI_CAPABILITIES));
    reportf("memhash=%016llx\n", (unsigned long long)semantic_memory_hash());
    append_events_to_report();
}

static void run_writenotify_case(bool oracle, unsigned int case_no, uint64_t flags,
                                 int ops_index, bool writeprotect, bool page_mkwrite,
                                 uint64_t prot_input, uint64_t prot_from_flags,
                                 bool bdi_capable, bool bdi_null)
{
    writenotify_fn fn = oracle ? oracle_vma_wants_writenotify : vma_wants_writenotify;
    bool ret;

    reset_world();
    bdi_null_result = bdi_null;
    pgprot_stub_result = prot_from_flags;
    if (!bdi_capable)
        wr32(bdi_store, OFF_BDI_CAPABILITIES, 0);
    setup_notify_vma(flags, ops_index, writeprotect, page_mkwrite, 0);
    ret = fn(vmas[0], prot_input);
    reportf("scenario=writenotify%u ret=%d prot=%llx generated=%llx bdi_cap=%u\n",
            case_no, ret,
            (unsigned long long)prot_input, (unsigned long long)prot_from_flags,
            rd32(bdi_store, OFF_BDI_CAPABILITIES));
    reportf("memhash=%016llx\n", (unsigned long long)semantic_memory_hash());
    append_events_to_report();
}

static void compare_reports(const char *name, const char *oracle_report,
                            const char *rust_report)
{
    if (oracle_trace_file)
        fprintf(oracle_trace_file, "=== %s ===\n%s\n", name, oracle_report);
    if (rust_trace_file)
        fprintf(rust_trace_file, "=== %s ===\n%s\n", name, rust_report);

    checks++;
    if (!strcmp(oracle_report, rust_report)) {
        printf("PASS %s\n", name);
        return;
    }
    failures++;
    printf("FAIL %s\n--- oracle ---\n%s\n--- rust ---\n%s\n",
           name, oracle_report, rust_report);
}

static void compare_batch(unsigned int scenario)
{
    char oracle_report[REPORT_CAP];
    char rust_report[REPORT_CAP];
    char name[64];

    run_batch_scenario(true, scenario);
    memcpy(oracle_report, report, report_len + 1);
    run_batch_scenario(false, scenario);
    memcpy(rust_report, report, report_len + 1);
    snprintf(name, sizeof(name), "batch%u", scenario);
    compare_reports(name, oracle_report, rust_report);
}

static void compare_dirty(unsigned int case_no, uint64_t flags, int ops_index,
                          bool writeprotect, bool page_mkwrite,
                          bool bdi_capable, bool bdi_null)
{
    char oracle_report[REPORT_CAP];
    char rust_report[REPORT_CAP];
    char name[64];

    run_dirty_case(true, case_no, flags, ops_index, writeprotect, page_mkwrite,
                   bdi_capable, bdi_null);
    memcpy(oracle_report, report, report_len + 1);
    run_dirty_case(false, case_no, flags, ops_index, writeprotect, page_mkwrite,
                   bdi_capable, bdi_null);
    memcpy(rust_report, report, report_len + 1);
    snprintf(name, sizeof(name), "dirty%u", case_no);
    compare_reports(name, oracle_report, rust_report);
}

static void compare_writenotify(unsigned int case_no, uint64_t flags, int ops_index,
                                bool writeprotect, bool page_mkwrite,
                                uint64_t prot_input, uint64_t prot_from_flags,
                                bool bdi_capable, bool bdi_null)
{
    char oracle_report[REPORT_CAP];
    char rust_report[REPORT_CAP];
    char name[64];

    run_writenotify_case(true, case_no, flags, ops_index, writeprotect, page_mkwrite,
                         prot_input, prot_from_flags, bdi_capable, bdi_null);
    memcpy(oracle_report, report, report_len + 1);
    run_writenotify_case(false, case_no, flags, ops_index, writeprotect, page_mkwrite,
                         prot_input, prot_from_flags, bdi_capable, bdi_null);
    memcpy(rust_report, report, report_len + 1);
    snprintf(name, sizeof(name), "write-notify%u", case_no);
    compare_reports(name, oracle_report, rust_report);
}

int main(void)
{
    setbuf(stdout, NULL);
    const char *oracle_trace = getenv("VMA_DIFF_ORACLE_TRACE");
    const char *rust_trace = getenv("VMA_DIFF_RUST_TRACE");
    if (oracle_trace) {
        oracle_trace_file = fopen(oracle_trace, "w");
        if (!oracle_trace_file) {
            perror(oracle_trace);
            return 2;
        }
    }
    if (rust_trace) {
        rust_trace_file = fopen(rust_trace, "w");
        if (!rust_trace_file) {
            perror(rust_trace);
            return 2;
        }
    }
    const uint64_t sw = VM_SHARED | VM_WRITE;

    for (unsigned int i = 0; i <= 5; i++)
        compare_batch(i);

    compare_dirty(0, 0, -1, false, false, true, false);
    compare_dirty(1, VM_WRITE, -1, false, false, true, false);
    compare_dirty(2, sw, -1, false, false, true, false);
    compare_dirty(3, sw, -1, false, false, false, false);
    compare_dirty(4, sw, 0, true, false, false, false);
    compare_dirty(5, sw, 0, false, true, false, false);

    /* Non-shared/non-writable exits before pgprot or writeback inspection. */
    compare_writenotify(0, 0, -1, false, false, 0x1111, 0x2222, true, false);
    /* writenotify method fields terminate true before pgprot inspection. */
    compare_writenotify(1, sw, 0, true, false, 0x1111, 0x2222, false, false);
    compare_writenotify(2, sw, 0, false, true, 0x1111, 0x2222, false, false);
    /* Deliberately mismatched protection transformation terminates false. */
    compare_writenotify(3, sw, -1, false, false, 0x1111, 0x2222, true, false);
    /* Choose input/generator values equal after the object-applied masks. */
    compare_writenotify(4, sw, -1, false, false,
                        0x0040ffffffffff2f8ULL, 0x0000000000000d07ULL,
                        true, false);
    compare_writenotify(5, sw, -1, false, false,
                        0x0040ffffffffff2f8ULL, 0x0000000000000d07ULL,
                        false, false);


    /* Exposed oracle-local helper arithmetic and list-shape tests. */
    compare_unit(U_LINEAR_INDEX, 1, 0x1000, 0x1000, 0);
    compare_unit(U_LINEAR_INDEX, 2, 0x1000, 0x2000, 0);
    compare_unit(U_LINEAR_INDEX, 3, 0x5000, 0x5123, 0x12345678);
    compare_unit(U_LINEAR_INDEX, 4, 0x1000000000000ULL, 0x1000000001000ULL, 0x89abcdef01234567ULL);
    compare_unit(U_LINEAR_INDEX, 5, 0xfffffffffffff000ULL, 0xffffffffffffffffULL, 0xffffffff00000001ULL);
    compare_unit(U_LINEAR_INDEX, 6, 0x8000, 0x1000, 0xfffffffffffffffeULL);

    compare_unit(U_FORK_CHILD, 1, 0, 0, 0);
    compare_unit(U_FORK_CHILD, 2, 1, 0, 0);
    compare_unit(U_FORK_CHILD, 3, 2, 0, 0);
    compare_unit(U_FORK_CHILD, 4, 3, 0, 0);
    compare_unit(U_FORK_CHILD, 5, 4, 0, 0);

    compare_unit(U_SHARED_MAYWRITE, 1, 0, 0, 0);
    compare_unit(U_SHARED_MAYWRITE, 2, VM_SHARED, 0, 0);
    compare_unit(U_SHARED_MAYWRITE, 3, VM_MAYWRITE, 0, 0);
    compare_unit(U_SHARED_MAYWRITE, 4, VM_SHARED | VM_MAYWRITE, 0, 0);
    compare_unit(U_SHARED_MAYWRITE, 5, VM_SHARED | VM_MAYWRITE | 0xffffff0000000000ULL, 0, 0);

    compare_unit(U_SHARED_WRITABLE, 1, 0, 0, 0);
    compare_unit(U_SHARED_WRITABLE, 2, VM_SHARED, 0, 0);
    compare_unit(U_SHARED_WRITABLE, 3, VM_WRITE, 0, 0);
    compare_unit(U_SHARED_WRITABLE, 4, VM_SHARED | VM_WRITE, 0, 0);
    compare_unit(U_SHARED_WRITABLE, 5, VM_SHARED | VM_WRITE | 0xffffff0000000000ULL, 0, 0);

    compare_unit(U_FS_WRITEBACK, 1, 0, 0, 0);       /* no file */
    compare_unit(U_FS_WRITEBACK, 2, 1, 0, 0);       /* no mapping */
    compare_unit(U_FS_WRITEBACK, 3, 1 | 2, 0, 0);   /* no host inode */
    compare_unit(U_FS_WRITEBACK, 4, 1 | 2 | 4, 0, 0);       /* incapable */
    compare_unit(U_FS_WRITEBACK, 5, 1 | 2 | 4 | 8, 0, 0);   /* capable */

    compare_unit(U_TI_FLAG, 1, 0, 0, 0);
    compare_unit(U_TI_FLAG, 2, 1, 0, 0);
    compare_unit(U_TI_FLAG, 3, 4, 2, 0);
    compare_unit(U_TI_FLAG, 4, 0x80000000ULL, 31, 0);
    compare_unit(U_TI_FLAG, 5, 0x8000000000000000ULL, 63, 0);

    compare_unit(U_SIGNAL_PENDING, 1, 0, 0, 0);
    compare_unit(U_SIGNAL_PENDING, 2, 2, 0, 0);       /* sigpending */
    compare_unit(U_SIGNAL_PENDING, 3, 4, 0, 0);       /* notify signal */
    compare_unit(U_SIGNAL_PENDING, 4, 4, 0x00800000, 0); /* suppressed notify */
    compare_unit(U_SIGNAL_PENDING, 5, 2 | 4, 0x00800000, 0);
    compare_unit(U_SIGNAL_PENDING, 6, 0, 0x00800000, 0);

    compare_unit(U_SECURITY_VM, 1, 0, 0, 0);
    compare_unit(U_SECURITY_VM, 2, 0, -12, 7);
    compare_unit(U_SECURITY_VM, 3, -13, 0, 9);
    compare_unit(U_SECURITY_VM, 4, -13, -12, 0xffffffffULL);

    compare_unit(U_UNACCT_MEMORY, 1, 0, 0, 0);
    compare_unit(U_UNACCT_MEMORY, 2, 1, 0, 0);
    compare_unit(U_UNACCT_MEMORY, 3, 0xfffffffffffff000ULL, 0, 0);

    compare_unit(U_END_WRITE_ALL, 1, 0, 0, 0);
    compare_unit(U_END_WRITE_ALL, 2, 1, 0, 0);
    compare_unit(U_END_WRITE_ALL, 3, 0xffffffff, 0, 0);

    compare_unit(U_START_WRITE, 1, 17, 17, 0);
    compare_unit(U_START_WRITE, 2, 17, 16, 0);
    compare_unit(U_START_WRITE, 3, 0xffffffff, 0xfffffffe, 0);

    compare_unit(U_MARK_DETACHED, 1, 1, 0, 0);
    compare_unit(U_MARK_DETACHED, 2, 2, 0, 0);
    compare_unit(U_MARK_DETACHED, 3, 0, 0, 0);
    compare_unit(U_MARK_DETACHED, 4, 0xffffffff, 0, 0);

    printf("vma targeted differential: checks=%u failures=%u\n", checks, failures);
    if (oracle_trace_file)
        fclose(oracle_trace_file);
    if (rust_trace_file)
        fclose(rust_trace_file);
    return failures ? 1 : 0;
}
