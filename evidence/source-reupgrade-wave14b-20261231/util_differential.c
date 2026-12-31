// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential harness for mm/util.  It executes exact machine code
 * from a renamed GCC oracle object and the genuine Rust object against one
 * controlled allocation, uaccess, mm/VMA, folio, overcommit, and mmap-action
 * environment.  Validation-only tooling: copied/renamed objects never enter
 * the kernel build.
 */
#define _GNU_SOURCE
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stddef.h>

#define ARRAY_SIZE(x) (sizeof(x) / sizeof((x)[0]))
#define PAGE_SIZE_C 4096UL
#define PAGE_MASK_LOW_C 0xfffUL
#define NPFN 2048U
#define PAGE_META_SIZE 0x40UL
#define FOLIO_META_SIZE 0x100UL
#define MAX_ERRNO 4095UL
#define INT_MAX_C 0x7fffffffU

#define ENOMEM_C 12
#define EFAULT_C 14
#define EINVAL_C 22
#define EINTR_C 4
#define EHWPOISON_C 133

#define GFP_KERNEL_C 0xcc0U
#define GFP_USER_C 0x100cc0U
#define GFP_NOWARN_C 0x2000U
#define GFP_ZERO_C 0x100U
#define FOLL_FORCE_C 8U
#define PF_RANDOMIZE_C 0x400000U
#define RLIMIT_MEMLOCK_C 8U

#define PG_HEAD_MASK_C (1UL << 6)
#define FOLIO_MAPPING_ANON_C 1UL
#define FOLIO_MAPPING_FLAGS_C 3UL
#define PGTY_BUDDY_C 0xf0U
#define PGTY_SLAB_C 0xf5U
#define PAGE_SNAPSHOT_FAITHFUL_C 1UL
#define PAGE_SNAPSHOT_PG_BUDDY_C 2UL

#define OFF_TASK_STACK 0x20UL
#define OFF_TASK_FLAGS 0x2cUL
#define OFF_TASK_MM 0x3c8UL
#define OFF_TASK_PID 0x448UL
#define OFF_TASK_COMM 0x598UL
#define OFF_TASK_SIGNAL 0x5d0UL
#define TASK_BYTES 0x800UL
#define OFF_SIGNAL_RLIM 0x188UL
#define SIGNAL_BYTES 0x300UL
#define OFF_KSTK_ESP 0x3ff0UL

#define OFF_MM_MMAP_LOCK 0x90UL
#define OFF_MM_LOCK_SEQ 0xc8UL
#define OFF_MM_TOTAL_VM 0xe0UL
#define OFF_MM_LOCKED_VM 0xe8UL
#define OFF_MM_ARG_LOCK 0x11cUL
#define OFF_MM_ARG_START 0x158UL
#define OFF_MM_ARG_END 0x160UL
#define OFF_MM_ENV_START 0x168UL
#define OFF_MM_ENV_END 0x170UL
#define MM_BYTES 0x400UL

#define OFF_VMA_START 0x00UL
#define OFF_VMA_END 0x08UL
#define OFF_VMA_MM 0x10UL
#define OFF_VMA_PAGE_PROT 0x18UL
#define OFF_VMA_FLAGS 0x20UL
#define OFF_VMA_OPS 0x48UL
#define OFF_VMA_PGOFF 0x50UL
#define OFF_VMA_FILE 0x58UL
#define OFF_VMA_PRIVATE 0x60UL
#define VMA_BYTES 0xc0UL

#define OFF_FILE_OP 0x08UL
#define OFF_FILE_MAPPING 0x10UL
#define OFF_FILE_REF 0x98UL
#define FILE_BYTES 0xa8UL
#define OFF_FOP_MMAP_PREPARE 0x108UL
#define FOP_BYTES 0x110UL
#define OFF_VMOPS_MAPPED 0x10UL
#define VMOPS_BYTES 0x20UL
#define OFF_MAPPING_RWSEM 0x78UL
#define MAPPING_BYTES 0x90UL

#define OFF_DESC_MM 0x00UL
#define OFF_DESC_FILE 0x08UL
#define OFF_DESC_START 0x10UL
#define OFF_DESC_END 0x18UL
#define OFF_DESC_PGOFF 0x20UL
#define OFF_DESC_VM_FILE 0x28UL
#define OFF_DESC_VMA_FLAGS 0x30UL
#define OFF_DESC_PAGE_PROT 0x38UL
#define OFF_DESC_VM_OPS 0x40UL
#define OFF_DESC_PRIVATE 0x48UL
#define OFF_DESC_ACTION 0x50UL
#define DESC_BYTES 0x80UL
#define OFF_ACTION_TYPE 0x20UL
#define OFF_ACTION_ERROR_OVERRIDE 0x24UL
#define OFF_ACTION_HIDE_BYTE 0x28UL

#define OFF_PAGE_FLAGS 0x00UL
#define OFF_PAGE_COMPOUND_INFO 0x08UL
#define OFF_PAGE_MAPPING 0x18UL
#define OFF_PAGE_TYPE 0x30UL
#define OFF_PAGE_REFCOUNT 0x34UL
#define OFF_FOLIO_ORDER_BYTE 0x40UL

#define OFF_PS_FOLIO 0x00UL
#define OFF_PS_PAGE 0x100UL
#define OFF_PS_PFN 0x140UL
#define OFF_PS_IDX 0x148UL
#define OFF_PS_FLAGS 0x150UL
#define PS_BYTES 0x160UL

#define MMAP_NOTHING_C 0U
#define MMAP_REMAP_PFN_C 1U
#define MMAP_IO_REMAP_PFN_C 2U
#define MMAP_SIMPLE_IO_REMAP_C 3U
#define MMAP_MAP_KERNEL_PAGES_C 4U

#define PTE_PRESENT_C 1UL
#define PTE_RW_C (1UL << 1)
#define PTE_ACCESSED_C (1UL << 5)
#define PTE_DIRTY_C (1UL << 6)
#define PTE_SAVED_DIRTY_C (1UL << 58)
#define PTE_IGNORED_MASK_C (PTE_DIRTY_C | PTE_SAVED_DIRTY_C | PTE_RW_C | PTE_ACCESSED_C)

#define ZERO_SIZE_PTR_VALUE 0x10UL

/* Exact object machine code addresses current-task storage through %gs in the
 * same way as the pid harness: the main userspace thread has zero GS base. */
uint64_t const_current_task;
uint64_t __preempt_count;

/* Undefined data environment consumed by both objects. */
uint64_t page_offset_base;
uint64_t vmemmap_base;
uint64_t _totalram_pages;
int vm_committed_as_batch;

/* assembly-emitted contiguous rodata boundary used by is_kernel_rodata(). */
extern char __start_rodata[];
extern char __end_rodata[];
__asm__(
    ".section .rodata\n"
    ".globl __start_rodata\n"
    "__start_rodata:\n"
    ".zero 4096\n"
    ".globl harness_rodata_string\n"
    "harness_rodata_string:\n"
    ".asciz \"rodata-duplicate\"\n"
    ".zero 4096\n"
    ".globl __end_rodata\n"
    "__end_rodata:\n"
    ".text\n"
);
extern char harness_rodata_string[];

/* -------------------------------------------------------------------------
 * transcript infrastructure
 * ------------------------------------------------------------------------- */

#define EVENT_CAP 16384U
#define REPORT_CAP (1024U * 1024U)

struct event {
    uint16_t code;
    int64_t a;
    int64_t b;
    int64_t c;
};

enum {
    EV_KMALLOC = 1,
    EV_KVMALLOC = 2,
    EV_VMALLOC = 3,
    EV_KFREE = 4,
    EV_KVFREE = 5,
    EV_COPY_FROM_USER = 6,
    EV_STRNLEN_USER = 7,
    EV_DOWN_READ = 8,
    EV_UP_READ = 9,
    EV_DOWN_WRITE = 10,
    EV_UP_WRITE = 11,
    EV_DOWN_WRITE_KILLABLE = 12,
    EV_RESET_VMA_SEQ = 13,
    EV_DO_MMAP = 14,
    EV_DO_MUNMAP = 15,
    EV_MM_POPULATE = 16,
    EV_FPUT = 17,
    EV_GET_TASK_MM = 18,
    EV_MMPUT = 19,
    EV_ACCESS_PROCESS_VM = 20,
    EV_RANDOM = 21,
    EV_PERCPU_ADD = 22,
    EV_PERCPU_SUM = 23,
    EV_RATELIMIT = 24,
    EV_PRINTK = 25,
    EV_COPY_PAGE = 26,
    EV_COPY_MC = 27,
    EV_MEMCMP = 28,
    EV_FREE_BUDDY = 29,
    EV_KMEM_DUMP = 30,
    EV_VMALLOC_DUMP = 31,
    EV_IS_VMALLOC = 32,
    EV_VIRT_VALID = 33,
    EV_REMAP_PREPARE = 34,
    EV_REMAP_COMPLETE = 35,
    EV_SIMPLE_IOREMAP = 36,
    EV_MAP_KERNEL_PREPARE = 37,
    EV_MAP_KERNEL_COMPLETE = 38,
    EV_SPIN_LOCK = 39,
    EV_SPIN_UNLOCK = 40,
    EV_KMEM_BUCKETS_CREATE = 41,
    EV_ARCH_PICK = 42,
    EV_KMALLOC_CALLER = 43,
};

static struct event events[EVENT_CAP];
static size_t event_count;
static char report_buf[REPORT_CAP];
static size_t report_len;
static char oracle_report[REPORT_CAP];
static char printk_buf[8192];
static size_t printk_len;
static uint64_t diff_checks;
static uint64_t failures;
static bool kmalloc_caller_class_only;

static void record_event(uint16_t code, int64_t a, int64_t b, int64_t c)
{
    size_t n = event_count++;
    if (n < EVENT_CAP) {
        events[n].code = code;
        events[n].a = a;
        events[n].b = b;
        events[n].c = c;
    }
}

static void reportf(const char *fmt, ...)
{
    va_list ap;
    int n;

    if (report_len >= REPORT_CAP)
        return;
    va_start(ap, fmt);
    n = vsnprintf(report_buf + report_len, REPORT_CAP - report_len, fmt, ap);
    va_end(ap);
    if (n < 0)
        return;
    if ((size_t)n >= REPORT_CAP - report_len)
        report_len = REPORT_CAP - 1;
    else
        report_len += (size_t)n;
}

static void harness_fail(const char *what)
{
    fprintf(stderr, "harness invariant failed: %s\n", what);
    exit(2);
}

static void require_true(bool value, const char *what)
{
    if (!value)
        harness_fail(what);
}

static uint64_t hash_bytes(const void *ptr, size_t len)
{
    const unsigned char *p = ptr;
    uint64_t h = 1469598103934665603ULL;
    size_t i;

    for (i = 0; i < len; i++) {
        h ^= p[i];
        h *= 1099511628211ULL;
    }
    return h;
}

static void append_events(void)
{
    size_t i;
    size_t n = event_count < EVENT_CAP ? event_count : EVENT_CAP;

    reportf("events-count=%zu\n", event_count);
    for (i = 0; i < n; i++) {
        reportf("event[%zu]=%u:%lld:%lld:%lld\n", i, events[i].code,
                (long long)events[i].a, (long long)events[i].b,
                (long long)events[i].c);
    }
    reportf("printk='%s'\n", printk_buf);
}

/* -------------------------------------------------------------------------
 * byte-wise exact-layout helpers
 * ------------------------------------------------------------------------- */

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

static void wrptr(void *base, size_t off, const void *ptr)
{
    wr64(base, off, (uint64_t)(uintptr_t)ptr);
}

static void *rdptr(const void *base, size_t off)
{
    return (void *)(uintptr_t)rd64(base, off);
}

/* -------------------------------------------------------------------------
 * controlled objects and pointer tags
 * ------------------------------------------------------------------------- */

static unsigned char task_store[TASK_BYTES] __attribute__((aligned(64)));
static unsigned char task_stack_store[0x4000] __attribute__((aligned(4096)));
static unsigned char signal_store[SIGNAL_BYTES] __attribute__((aligned(64)));
static unsigned char mm_store[MM_BYTES] __attribute__((aligned(64)));
static unsigned char vma_store[VMA_BYTES] __attribute__((aligned(64)));
static unsigned char desc_store[DESC_BYTES] __attribute__((aligned(64)));
static unsigned char file_a_store[FILE_BYTES] __attribute__((aligned(64)));
static unsigned char file_b_store[FILE_BYTES] __attribute__((aligned(64)));
static unsigned char fops_store[FOP_BYTES] __attribute__((aligned(64)));
static unsigned char vmops_store[VMOPS_BYTES] __attribute__((aligned(64)));
static unsigned char mapping_store[MAPPING_BYTES] __attribute__((aligned(64)));

static void *taskp(void) { return task_store; }
static void *mmp(void) { return mm_store; }
static void *vmap(void) { return vma_store; }
static void *descp(void) { return desc_store; }
static void *filea(void) { return file_a_store; }
static void *fileb(void) { return file_b_store; }
static void *fopsp(void) { return fops_store; }
static void *vmopsp(void) { return vmops_store; }
static void *mappingp(void) { return mapping_store; }

static int64_t ptr_tag(const void *ptr)
{
    if (!ptr) return 0;
    if (ptr == taskp()) return 1;
    if (ptr == mmp()) return 2;
    if (ptr == vmap()) return 3;
    if (ptr == descp()) return 4;
    if (ptr == filea()) return 5;
    if (ptr == fileb()) return 6;
    if (ptr == fopsp()) return 7;
    if (ptr == vmopsp()) return 8;
    if (ptr == mappingp()) return 9;
    if (ptr == signal_store) return 10;
    if (ptr == task_stack_store) return 11;
    if (ptr == (void *)((unsigned char *)descp() + OFF_DESC_ACTION)) return 12;
    return 99;
}

/* direct-map/vmemmap model */
static unsigned char vmemmap_storage[NPFN * PAGE_META_SIZE] __attribute__((aligned(64)));
static unsigned char directmap_storage[NPFN * PAGE_SIZE_C] __attribute__((aligned(4096)));

static void *page_ptr(unsigned long pfn)
{
    require_true(pfn < NPFN, "pfn range");
    return vmemmap_storage + pfn * PAGE_META_SIZE;
}

static void *direct_ptr(unsigned long pfn)
{
    require_true(pfn < NPFN, "direct pfn range");
    return directmap_storage + pfn * PAGE_SIZE_C;
}

static unsigned long pfn_of_page(const void *page)
{
    return ((const unsigned char *)page - vmemmap_storage) / PAGE_META_SIZE;
}

/* -------------------------------------------------------------------------
 * allocation and string/uaccess extern models
 * ------------------------------------------------------------------------- */

struct alloc_rec {
    void *ptr;
    size_t size;
    int kind;
    bool active;
};

#define ALLOC_CAP 4096U
static struct alloc_rec allocs[ALLOC_CAP];
static size_t alloc_count;
static int kmalloc_fail_after = -1;
static int kvmalloc_fail_after = -1;
static int vmalloc_fail_after = -1;
static size_t copy_uncopied;
static bool copy_never_copies;

static void register_alloc(void *ptr, size_t size, int kind)
{
    size_t i;
    if (!ptr || (uintptr_t)ptr == ZERO_SIZE_PTR_VALUE)
        return;
    for (i = 0; i < alloc_count; i++) {
        if (!allocs[i].active) {
            allocs[i].ptr = ptr;
            allocs[i].size = size;
            allocs[i].kind = kind;
            allocs[i].active = true;
            return;
        }
    }
    require_true(alloc_count < ALLOC_CAP, "allocation table capacity");
    allocs[alloc_count].ptr = ptr;
    allocs[alloc_count].size = size;
    allocs[alloc_count].kind = kind;
    allocs[alloc_count].active = true;
    alloc_count++;
}

static struct alloc_rec *find_alloc(const void *ptr)
{
    size_t i;
    for (i = 0; i < alloc_count; i++) {
        if (allocs[i].active && allocs[i].ptr == ptr)
            return &allocs[i];
    }
    return NULL;
}

static void cleanup_allocations(void)
{
    size_t i;
    for (i = 0; i < alloc_count; i++) {
        if (allocs[i].active) {
            free(allocs[i].ptr);
            allocs[i].active = false;
        }
    }
}

static void *alloc_common(size_t size, int kind, int *fail_after)
{
    void *p;

    if (fail_after && *fail_after == 0) {
        (*fail_after)--;
        return NULL;
    }
    if (fail_after && *fail_after > 0)
        (*fail_after)--;
    if (size == 0)
        return (void *)(uintptr_t)ZERO_SIZE_PTR_VALUE;
    if (size > (256U << 20)) {
        /* The harness can still model huge successful allocation metadata with
         * a small backing page.  This is essential for exercising the explicit
         * copy_from_user INT_MAX rejection without copying huge ranges. */
        if (size != (size_t)INT_MAX_C + 1)
            return NULL;
        p = calloc(1, 64);
    } else {
        p = calloc(1, size);
    }
    require_true(p != NULL, "host allocation");
    memset(p, 0xa5, size < 64 ? size : 64);
    register_alloc(p, size, kind);
    return p;
}

void *__kmalloc_node_track_caller_noprof(size_t size, unsigned int flags,
                                         int node, unsigned long caller)
{
    void *p;
    record_event(EV_KMALLOC, (int64_t)size, flags, node);
    record_event(EV_KMALLOC_CALLER,
                 kmalloc_caller_class_only ? (caller != 0) : (int64_t)caller, 0, 0);
    p = alloc_common(size, 1, &kmalloc_fail_after);
    record_event(EV_KMALLOC, (int64_t)size, p != NULL, 0);
    return p;
}

void *__kvmalloc_node_noprof(size_t size, unsigned long align, unsigned int flags,
                             int node)
{
    void *p;
    record_event(EV_KVMALLOC, (int64_t)size, flags, node);
    p = alloc_common(size, 2, &kvmalloc_fail_after);
    record_event(EV_KVMALLOC, (int64_t)size, p != NULL, (int64_t)align);
    return p;
}

void *__vmalloc_noprof(unsigned long size, unsigned int flags)
{
    void *p;
    record_event(EV_VMALLOC, (int64_t)size, flags, 0);
    p = alloc_common(size, 3, &vmalloc_fail_after);
    record_event(EV_VMALLOC, (int64_t)size, p != NULL, 0);
    return p;
}

void kfree(const void *ptr)
{
    struct alloc_rec *rec = find_alloc(ptr);
    record_event(EV_KFREE, rec ? (int64_t)rec->size : -1, rec ? (int64_t)rec->kind : 0, ptr != NULL);
    if (rec) {
        rec->active = false;
        free(rec->ptr);
    }
}

void kvfree(const void *ptr)
{
    struct alloc_rec *rec = find_alloc(ptr);
    record_event(EV_KVFREE, rec ? (int64_t)rec->size : -1, rec ? (int64_t)rec->kind : 0, ptr != NULL);
    if (rec) {
        rec->active = false;
        free(rec->ptr);
    }
}

unsigned long _copy_from_user(void *to, const void *from, unsigned long len)
{
    unsigned long uncopied = copy_uncopied;
    unsigned long ncopy = len;

    if (copy_never_copies)
        uncopied = len;
    if (uncopied > len)
        uncopied = len;
    ncopy = len - uncopied;
    memmove(to, from, ncopy);
    record_event(EV_COPY_FROM_USER, (int64_t)len, (int64_t)ncopy,
                 (int64_t)hash_bytes(from, ncopy < 64 ? ncopy : 64));
    return uncopied;
}

size_t strlen(const char *s)
{
    const char *p = s;
    while (*p)
        p++;
    return (size_t)(p - s);
}

size_t strnlen(const char *s, size_t max)
{
    size_t i;
    for (i = 0; i < max; i++) {
        if (!s[i])
            break;
    }
    return i;
}

long strnlen_user(const char *s, long count)
{
    long i;

    record_event(EV_STRNLEN_USER, count, 0, 0);
    if (count <= 0)
        return 0;
    for (i = 0; i < count; i++) {
        if (s[i] == 0)
            return i + 1;
    }
    return count + 1;
}

int memcmp(const void *a, const void *b, size_t len)
{
    const unsigned char *pa = a, *pb = b;
    size_t i;
    int ret = 0;

    for (i = 0; i < len; i++) {
        if (pa[i] != pb[i]) {
            ret = (int)pa[i] - (int)pb[i];
            break;
        }
    }
    record_event(EV_MEMCMP, (int64_t)len, ret, i < len ? (int64_t)i : -1);
    return ret;
}

void *kmem_buckets_create(const char *name, unsigned int flags,
                          unsigned int useroffset, unsigned int usersize,
                          void (*ctor)(void *))
{
    static int buckets_singleton;
    record_event(EV_KMEM_BUCKETS_CREATE, flags, useroffset, usersize);
    require_true(name && strcmp(name, "memdup_user") == 0, "bucket name");
    require_true(ctor == NULL, "bucket ctor");
    return &buckets_singleton;
}

/* -------------------------------------------------------------------------
 * locking, mmap, task, random, accounting and diagnostic extern models
 * ------------------------------------------------------------------------- */

static int down_write_killable_result;
static unsigned long do_mmap_result;
static unsigned long do_mmap_populate;
static int do_mmap_calls;
static unsigned long ratelimit_result;
static uint64_t random_state;
static int copy_mc_fail_count;
static int free_buddy_result;
static int kmem_dump_result;
static int vmalloc_dump_result;
static int is_vmalloc_result;
static int virt_valid_result;
static int remap_prepare_result;
static int remap_complete_result;
static int simple_ioremap_result;
static int map_kernel_prepare_result;
static int map_kernel_complete_result;

void down_read(void *sem) { record_event(EV_DOWN_READ, ptr_tag(sem), rd64(sem, 0), 0); }
void up_read(void *sem) { record_event(EV_UP_READ, ptr_tag(sem), rd64(sem, 0), 0); }
void down_write(void *sem) { record_event(EV_DOWN_WRITE, ptr_tag(sem), rd64(sem, 0), 0); }
void up_write(void *sem) { record_event(EV_UP_WRITE, ptr_tag(sem), rd64(sem, 0), 0); }
int down_write_killable(void *sem)
{
    record_event(EV_DOWN_WRITE_KILLABLE, ptr_tag(sem), rd64(sem, 0), down_write_killable_result);
    return down_write_killable_result;
}
void __mm_reset_vma_seqcounts(void *mm) { record_event(EV_RESET_VMA_SEQ, ptr_tag(mm), 0, 0); }
void _raw_spin_lock(void *lock) { record_event(EV_SPIN_LOCK, ptr_tag(lock), 0, 0); }
void _raw_spin_unlock(void *lock) { record_event(EV_SPIN_UNLOCK, ptr_tag(lock), 0, 0); }

unsigned long do_mmap(void *file, unsigned long addr, unsigned long len,
                      unsigned long prot, unsigned long flag, void *vma_flags,
                      unsigned long pgoff, unsigned long *populate, void *uf)
{
    (void)vma_flags;
    do_mmap_calls++;
    *populate = do_mmap_populate;
    record_event(EV_DO_MMAP, (int64_t)addr, (int64_t)len, (int64_t)pgoff);
    record_event(EV_DO_MMAP, (int64_t)prot, (int64_t)flag, ptr_tag(file));
    record_event(EV_DO_MMAP, (int64_t)do_mmap_result, (int64_t)do_mmap_populate, ptr_tag(uf));
    return do_mmap_result;
}

int do_munmap(void *mm, unsigned long start, size_t len, void *uf)
{
    record_event(EV_DO_MUNMAP, ptr_tag(mm), (int64_t)start, (int64_t)len);
    record_event(EV_DO_MUNMAP, ptr_tag(uf), 0, 0);
    return 0;
}

int __mm_populate(unsigned long addr, unsigned long len, int ignore_errors)
{
    record_event(EV_MM_POPULATE, (int64_t)addr, (int64_t)len, ignore_errors);
    return 0;
}

void fput(void *file) { record_event(EV_FPUT, ptr_tag(file), 0, 0); }

void *get_task_mm(void *task)
{
    void *mm = rdptr(task, OFF_TASK_MM);
    record_event(EV_GET_TASK_MM, ptr_tag(task), ptr_tag(mm), 0);
    return mm;
}

void mmput(void *mm) { record_event(EV_MMPUT, ptr_tag(mm), 0, 0); }

uint64_t get_random_u64(void)
{
    uint64_t x = random_state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    random_state = x;
    record_event(EV_RANDOM, (int64_t)x, 0, 0);
    return x;
}

void percpu_counter_add_batch(void *fbc, int64_t amount, int32_t batch)
{
    int64_t old = (int64_t)rd64(fbc, 8);
    wr64(fbc, 8, (uint64_t)(old + amount));
    record_event(EV_PERCPU_ADD, amount, batch, (int64_t)(old + amount));
}

int64_t __percpu_counter_sum(void *fbc)
{
    int64_t value = (int64_t)rd64(fbc, 8);
    record_event(EV_PERCPU_SUM, value, 0, 0);
    return value;
}

int ___ratelimit(void *rs, const char *func)
{
    record_event(EV_RATELIMIT, func && strcmp(func, "__vm_enough_memory") == 0,
                 (int64_t)ratelimit_result, rd32(rs, 4));
    return (int)ratelimit_result;
}

int _printk(const char *fmt, ...)
{
    va_list ap;
    int n;

    record_event(EV_PRINTK, 0, 0, 0);
    va_start(ap, fmt);
    n = vsnprintf(printk_buf + printk_len, sizeof(printk_buf) - printk_len, fmt, ap);
    va_end(ap);
    if (n > 0) {
        size_t add = (size_t)n;
        if (add >= sizeof(printk_buf) - printk_len)
            printk_len = sizeof(printk_buf) - 1;
        else
            printk_len += add;
    }
    return n;
}

void copy_page(void *to, void *from)
{
    memmove(to, from, PAGE_SIZE_C);
    record_event(EV_COPY_PAGE, (int64_t)hash_bytes(from, PAGE_SIZE_C),
                 (int64_t)hash_bytes(to, PAGE_SIZE_C), 0);
}

unsigned long copy_mc_to_kernel(void *to, const void *from, unsigned int len)
{
    unsigned long ret = 0;

    if (copy_mc_fail_count) {
        copy_mc_fail_count--;
        ret = len ? 1 : 0;
    } else {
        memmove(to, from, len);
    }
    record_event(EV_COPY_MC, len, (int64_t)ret, (int64_t)hash_bytes(from, 32));
    return ret;
}

int is_free_buddy_page(const void *page)
{
    record_event(EV_FREE_BUDDY, (int64_t)pfn_of_page(page), free_buddy_result, 0);
    return free_buddy_result;
}

int kmem_dump_obj(void *object)
{
    record_event(EV_KMEM_DUMP, ptr_tag(object), kmem_dump_result, 0);
    return kmem_dump_result;
}

int vmalloc_dump_obj(void *object)
{
    record_event(EV_VMALLOC_DUMP, ptr_tag(object), vmalloc_dump_result, 0);
    return vmalloc_dump_result;
}

int is_vmalloc_addr(const void *object)
{
    record_event(EV_IS_VMALLOC, ptr_tag(object), is_vmalloc_result, 0);
    return is_vmalloc_result;
}

int __virt_addr_valid(unsigned long object)
{
    record_event(EV_VIRT_VALID, (int64_t)object, virt_valid_result, 0);
    return virt_valid_result;
}

void arch_pick_mmap_layout(void *mm, void *rlim)
{
    record_event(EV_ARCH_PICK, ptr_tag(mm), ptr_tag(rlim), 0);
}

/* mmap action provider stubs. */
int remap_pfn_range_prepare(void *desc)
{
    unsigned char *action = (unsigned char *)desc + OFF_DESC_ACTION;
    record_event(EV_REMAP_PREPARE, ptr_tag(desc), (int64_t)rd64(action, 0),
                 (int64_t)rd64(action, 8));
    record_event(EV_REMAP_PREPARE, (int64_t)rd64(action, 16),
                 (int64_t)rd64(action, 24), remap_prepare_result);
    return remap_prepare_result;
}

int remap_pfn_range_complete(void *vma, void *action)
{
    record_event(EV_REMAP_COMPLETE, ptr_tag(vma), (int64_t)rd64(action, 0),
                 remap_complete_result);
    return remap_complete_result;
}

int simple_ioremap_prepare(void *desc)
{
    unsigned char *action = (unsigned char *)desc + OFF_DESC_ACTION;
    record_event(EV_SIMPLE_IOREMAP, ptr_tag(desc), (int64_t)rd64(action, 0),
                 (int64_t)rd64(action, 8));
    return simple_ioremap_result;
}

int map_kernel_pages_prepare(void *desc)
{
    unsigned char *action = (unsigned char *)desc + OFF_DESC_ACTION;
    record_event(EV_MAP_KERNEL_PREPARE, ptr_tag(desc), (int64_t)rd64(action, 0),
                 (int64_t)rd64(action, 16));
    return map_kernel_prepare_result;
}

int map_kernel_pages_complete(void *vma, void *action)
{
    record_event(EV_MAP_KERNEL_COMPLETE, ptr_tag(vma), (int64_t)rd64(action, 0),
                 map_kernel_complete_result);
    return map_kernel_complete_result;
}

/* access_process_vm model */
static unsigned char arg_bytes[512];
static unsigned char env_bytes[512];
static size_t arg_available;
static size_t env_available;
static int access_override[8];
static unsigned int access_call_index;

int access_process_vm(void *task, unsigned long addr, void *buf, int len, unsigned int flags)
{
    const unsigned char *src = NULL;
    size_t avail = 0;
    int n = len;
    int override;

    if (access_call_index < ARRAY_SIZE(access_override))
        override = access_override[access_call_index];
    else
        override = -1;
    if (addr >= 0x100000UL && addr < 0x100000UL + sizeof(arg_bytes)) {
        src = arg_bytes + (addr - 0x100000UL);
        avail = arg_available - (addr - 0x100000UL);
    } else if (addr >= 0x200000UL && addr < 0x200000UL + sizeof(env_bytes)) {
        src = env_bytes + (addr - 0x200000UL);
        avail = env_available - (addr - 0x200000UL);
    }
    if ((size_t)n > avail)
        n = (int)avail;
    if (override >= 0 && override < n)
        n = override;
    if (n < 0)
        n = 0;
    if (src && n > 0)
        memcpy(buf, src, (size_t)n);
    else if (n > 0)
        memset(buf, 0xaa, (size_t)n);
    record_event(EV_ACCESS_PROCESS_VM, ptr_tag(task), (int64_t)addr, len);
    record_event(EV_ACCESS_PROCESS_VM, n, flags, (int64_t)hash_bytes(buf, n < 64 ? (size_t)n : 64));
    access_call_index++;
    return n;
}

/* -------------------------------------------------------------------------
 * object entry points and implementation-private state
 * ------------------------------------------------------------------------- */

extern unsigned long sysctl_admin_reserve_kbytes;
extern unsigned long oracle_sysctl_admin_reserve_kbytes;
extern unsigned long sysctl_user_reserve_kbytes;
extern unsigned long oracle_sysctl_user_reserve_kbytes;
extern int sysctl_overcommit_memory;
extern int oracle_sysctl_overcommit_memory;
extern int sysctl_max_map_count;
extern int oracle_sysctl_max_map_count;
extern unsigned char vm_committed_as[40];
extern unsigned char oracle_vm_committed_as[40];
extern unsigned long rust_sysctl_overcommit_kbytes __asm__("rust_sysctl_overcommit_kbytes");
extern unsigned long oracle_sysctl_overcommit_kbytes __asm__("oracle_sysctl_overcommit_kbytes");
extern int rust_sysctl_overcommit_ratio __asm__("rust_sysctl_overcommit_ratio");
extern int oracle_sysctl_overcommit_ratio __asm__("oracle_sysctl_overcommit_ratio");

typedef void (*void_cvoidp_t)(const void *);
typedef char *(*kstrdup_t)(const char *, unsigned int);
typedef const char *(*kstrdup_const_t)(const char *, unsigned int);
typedef char *(*kstrndup_t)(const char *, size_t, unsigned int);
typedef void *(*memdup_t)(const void *, size_t, unsigned int);
typedef void *(*memdup_array_t)(const void *, size_t, size_t, unsigned int);
typedef void *(*memdup_user_t)(const void *, size_t);
typedef char *(*strndup_user_t)(const char *, long);
typedef int (*vma_stack_t)(const void *);
typedef void (*vma_set_file_t)(void *, void *);
typedef unsigned long (*randomize_stack_top_t)(unsigned long);
typedef unsigned long (*randomize_page_t)(unsigned long, unsigned long);
typedef int (*account_locked_t)(void *, unsigned long, unsigned long);
typedef unsigned long (*vm_mmap_pgoff_t)(void *, unsigned long, unsigned long,
                                         unsigned long, unsigned long, unsigned long);
typedef unsigned long (*vm_mmap_t)(void *, unsigned long, unsigned long,
                                   unsigned long, unsigned long, unsigned long);
typedef void *(*vmalloc_array_t)(size_t, size_t, unsigned int);
typedef void *(*folio_ptr_t)(void *);
typedef void *(*anon_vma_t)(const void *);
typedef void (*folio_copy_t)(void *, void *);
typedef unsigned int (*folio_mc_copy_t)(void *, void *);
typedef unsigned long (*vm_commit_limit_t)(void);
typedef int64_t (*vm_memory_committed_t)(void);
typedef int (*vm_enough_t)(void *, long, int);
typedef int (*get_cmdline_t)(void *, void *, int);
typedef int (*memcmp_pages_t)(const void *, const void *);
typedef void (*void_voidp_t)(void *);
typedef void (*snapshot_page_t)(void *, const void *);
typedef unsigned int (*folio_pte_batch_t)(void *, void *, unsigned long, unsigned int);
typedef void (*compat_set_desc_t)(void *, const void *, const void *);
typedef int (*compat_vma_mmap_t)(void *, void *);
typedef int (*__compat_vma_mmap_t)(void *, void *);
typedef int (*mmap_action_prepare_t)(void *);
typedef int (*mmap_action_complete_t)(void *, void *, bool);
typedef int (*init_buckets_t)(void);

extern void kfree_const(const void *); extern void oracle_kfree_const(const void *);
extern char *kstrdup(const char *, unsigned int); extern char *oracle_kstrdup(const char *, unsigned int);
extern const char *kstrdup_const(const char *, unsigned int); extern const char *oracle_kstrdup_const(const char *, unsigned int);
extern char *kstrndup(const char *, size_t, unsigned int); extern char *oracle_kstrndup(const char *, size_t, unsigned int);
extern void *kmemdup_noprof(const void *, size_t, unsigned int); extern void *oracle_kmemdup_noprof(const void *, size_t, unsigned int);
extern void *kmemdup_array(const void *, size_t, size_t, unsigned int); extern void *oracle_kmemdup_array(const void *, size_t, size_t, unsigned int);
extern void *kvmemdup(const void *, size_t, unsigned int); extern void *oracle_kvmemdup(const void *, size_t, unsigned int);
extern void *kmemdup_nul(const void *, size_t, unsigned int); extern void *oracle_kmemdup_nul(const void *, size_t, unsigned int);
extern void *memdup_user(const void *, size_t); extern void *oracle_memdup_user(const void *, size_t);
extern void *vmemdup_user(const void *, size_t); extern void *oracle_vmemdup_user(const void *, size_t);
extern char *strndup_user(const char *, long); extern char *oracle_strndup_user(const char *, long);
extern void *memdup_user_nul(const void *, size_t); extern void *oracle_memdup_user_nul(const void *, size_t);
extern int vma_is_stack_for_current(const void *); extern int oracle_vma_is_stack_for_current(const void *);
extern void vma_set_file(void *, void *); extern void oracle_vma_set_file(void *, void *);
extern unsigned long randomize_stack_top(unsigned long); extern unsigned long oracle_randomize_stack_top(unsigned long);
extern unsigned long randomize_page(unsigned long, unsigned long); extern unsigned long oracle_randomize_page(unsigned long, unsigned long);
extern int __account_locked_vm(void *, unsigned long, bool, const void *, bool); extern int oracle___account_locked_vm(void *, unsigned long, bool, const void *, bool);
extern int account_locked_vm(void *, unsigned long, unsigned long); extern int oracle_account_locked_vm(void *, unsigned long, unsigned long);
extern unsigned long vm_mmap_pgoff(void *, unsigned long, unsigned long, unsigned long, unsigned long, unsigned long); extern unsigned long oracle_vm_mmap_pgoff(void *, unsigned long, unsigned long, unsigned long, unsigned long, unsigned long);
extern unsigned long vm_mmap(void *, unsigned long, unsigned long, unsigned long, unsigned long, unsigned long); extern unsigned long oracle_vm_mmap(void *, unsigned long, unsigned long, unsigned long, unsigned long, unsigned long);
extern void *__vmalloc_array_noprof(size_t, size_t, unsigned int); extern void *oracle___vmalloc_array_noprof(size_t, size_t, unsigned int);
extern void *vmalloc_array_noprof(size_t, size_t, unsigned int); extern void *oracle_vmalloc_array_noprof(size_t, size_t, unsigned int);
extern void *__vcalloc_noprof(size_t, size_t, unsigned int); extern void *oracle___vcalloc_noprof(size_t, size_t, unsigned int);
extern void *vcalloc_noprof(size_t, size_t, unsigned int); extern void *oracle_vcalloc_noprof(size_t, size_t, unsigned int);
extern void *folio_anon_vma(const void *); extern void *oracle_folio_anon_vma(const void *);
extern void *folio_mapping(void *); extern void *oracle_folio_mapping(void *);
extern void folio_copy(void *, void *); extern void oracle_folio_copy(void *, void *);
extern unsigned int folio_mc_copy(void *, void *); extern unsigned int oracle_folio_mc_copy(void *, void *);
extern unsigned long vm_commit_limit(void); extern unsigned long oracle_vm_commit_limit(void);
extern int64_t vm_memory_committed(void); extern int64_t oracle_vm_memory_committed(void);
extern int __vm_enough_memory(void *, long, int); extern int oracle___vm_enough_memory(void *, long, int);
extern int get_cmdline(void *, void *, int); extern int oracle_get_cmdline(void *, void *, int);
extern int memcmp_pages(const void *, const void *); extern int oracle_memcmp_pages(const void *, const void *);
extern void mem_dump_obj(void *); extern void oracle_mem_dump_obj(void *);
extern void page_offline_freeze(void); extern void oracle_page_offline_freeze(void);
extern void page_offline_thaw(void); extern void oracle_page_offline_thaw(void);
extern void page_offline_begin(void); extern void oracle_page_offline_begin(void);
extern void page_offline_end(void); extern void oracle_page_offline_end(void);
extern void snapshot_page(void *, const void *); extern void oracle_snapshot_page(void *, const void *);
extern unsigned int folio_pte_batch(void *, void *, unsigned long, unsigned int); extern unsigned int oracle_folio_pte_batch(void *, void *, unsigned long, unsigned int);
extern void compat_set_desc_from_vma(void *, const void *, const void *); extern void oracle_compat_set_desc_from_vma(void *, const void *, const void *);
extern int __compat_vma_mmap(void *, void *); extern int oracle___compat_vma_mmap(void *, void *);
extern int compat_vma_mmap(void *, void *); extern int oracle_compat_vma_mmap(void *, void *);
extern int mmap_action_prepare(void *); extern int oracle_mmap_action_prepare(void *);
extern int mmap_action_complete(void *, void *, bool); extern int oracle_mmap_action_complete(void *, void *, bool);

extern int rust_init_user_buckets(void) __asm__("rust_init_user_buckets");
extern int oracle_init_user_buckets(void) __asm__("oracle_init_user_buckets");

/* -------------------------------------------------------------------------
 * generic reporting, environment reset, and differential runner
 * ------------------------------------------------------------------------- */

static bool is_err_value_ptr(const void *ptr)
{
    return (uintptr_t)ptr >= (uintptr_t)-MAX_ERRNO;
}

static void silent_release(void *ptr)
{
    struct alloc_rec *rec = find_alloc(ptr);
    if (rec) {
        rec->active = false;
        free(rec->ptr);
    }
}

static void report_ptr_value(const char *name, const void *ptr, size_t inspect_len)
{
    if (!ptr) {
        reportf("%s=null\n", name);
    } else if ((uintptr_t)ptr == ZERO_SIZE_PTR_VALUE) {
        reportf("%s=zero-size\n", name);
    } else if (is_err_value_ptr(ptr)) {
        reportf("%s=err:%ld\n", name, (long)(intptr_t)ptr);
    } else {
        struct alloc_rec *rec = find_alloc(ptr);
        size_t n = inspect_len;
        if (rec && rec->size < n)
            n = rec->size;
        reportf("%s=obj kind=%d size=%zu hash=%016lx\n", name,
                rec ? rec->kind : -1, rec ? rec->size : 0,
                hash_bytes(ptr, n));
    }
}

static void report_cstring_value(const char *name, const char *ptr)
{
    if (!ptr) {
        reportf("%s=null\n", name);
    } else if ((uintptr_t)ptr == ZERO_SIZE_PTR_VALUE) {
        reportf("%s=zero-size\n", name);
    } else if (is_err_value_ptr(ptr)) {
        reportf("%s=err:%ld\n", name, (long)(intptr_t)ptr);
    } else {
        size_t n = strnlen(ptr, 512);
        reportf("%s=strlen=%zu hash=%016lx\n", name, n, hash_bytes(ptr, n));
    }
}

static void clear_controlled_memory(void)
{
    memset(task_store, 0, sizeof(task_store));
    memset(task_stack_store, 0, sizeof(task_stack_store));
    memset(signal_store, 0, sizeof(signal_store));
    memset(mm_store, 0, sizeof(mm_store));
    memset(vma_store, 0, sizeof(vma_store));
    memset(desc_store, 0, sizeof(desc_store));
    memset(file_a_store, 0, sizeof(file_a_store));
    memset(file_b_store, 0, sizeof(file_b_store));
    memset(fops_store, 0, sizeof(fops_store));
    memset(vmops_store, 0, sizeof(vmops_store));
    memset(mapping_store, 0, sizeof(mapping_store));
    memset(arg_bytes, 0, sizeof(arg_bytes));
    memset(env_bytes, 0, sizeof(env_bytes));
    memset(vmemmap_storage, 0, sizeof(vmemmap_storage));
    memset(directmap_storage, 0, sizeof(directmap_storage));
}

static void reset_object_state(void)
{
    sysctl_admin_reserve_kbytes = 1UL << 13;
    oracle_sysctl_admin_reserve_kbytes = 1UL << 13;
    sysctl_user_reserve_kbytes = 1UL << 17;
    oracle_sysctl_user_reserve_kbytes = 1UL << 17;
    sysctl_overcommit_memory = 0;
    oracle_sysctl_overcommit_memory = 0;
    sysctl_max_map_count = 65530;
    oracle_sysctl_max_map_count = 65530;
    memset(vm_committed_as, 0, sizeof(vm_committed_as));
    memset(oracle_vm_committed_as, 0, sizeof(oracle_vm_committed_as));
    rust_sysctl_overcommit_kbytes = 0;
    oracle_sysctl_overcommit_kbytes = 0;
    rust_sysctl_overcommit_ratio = 50;
    oracle_sysctl_overcommit_ratio = 50;
}

static void reset_environment(void)
{
    cleanup_allocations();
    memset(allocs, 0, sizeof(allocs));
    alloc_count = 0;
    event_count = 0;
    report_len = 0;
    report_buf[0] = '\0';
    printk_len = 0;
    printk_buf[0] = '\0';
    kmalloc_fail_after = -1;
    kvmalloc_fail_after = -1;
    vmalloc_fail_after = -1;
    copy_uncopied = 0;
    copy_never_copies = false;
    down_write_killable_result = 0;
    do_mmap_result = 0x30000000UL;
    do_mmap_populate = 0;
    do_mmap_calls = 0;
    ratelimit_result = 1;
    random_state = 0x9e3779b97f4a7c15ULL;
    copy_mc_fail_count = 0;
    free_buddy_result = 1;
    kmem_dump_result = 0;
    vmalloc_dump_result = 0;
    is_vmalloc_result = 0;
    virt_valid_result = 1;
    remap_prepare_result = 0;
    remap_complete_result = 0;
    simple_ioremap_result = 0;
    map_kernel_prepare_result = 0;
    map_kernel_complete_result = 0;
    memset(access_override, 0xff, sizeof(access_override));
    access_call_index = 0;

    clear_controlled_memory();
    reset_object_state();
    page_offset_base = (uint64_t)(uintptr_t)directmap_storage;
    vmemmap_base = (uint64_t)(uintptr_t)vmemmap_storage;
    _totalram_pages = 1024;
    vm_committed_as_batch = 32;
    const_current_task = (uint64_t)(uintptr_t)task_store;

    wrptr(task_store, OFF_TASK_STACK, task_stack_store);
    wrptr(task_store, OFF_TASK_MM, mm_store);
    wrptr(task_store, OFF_TASK_SIGNAL, signal_store);
    wr32(task_store, OFF_TASK_PID, 4242);
    memcpy(task_store + OFF_TASK_COMM, "harness-task\0", 13);
    wr64(mm_store + OFF_MM_TOTAL_VM, 0, 64);
    wr64(mm_store + OFF_MM_LOCKED_VM, 0, 0);
    wr64(mm_store + OFF_MM_ARG_START, 0, 0x100000UL);
    wr64(mm_store + OFF_MM_ARG_END, 0, 0x100040UL);
    wr64(mm_store + OFF_MM_ENV_START, 0, 0x200000UL);
    wr64(mm_store + OFF_MM_ENV_END, 0, 0x200040UL);
    wrptr(vma_store, OFF_VMA_MM, mm_store);
    wrptr(file_a_store, OFF_FILE_OP, fops_store);
    wrptr(file_a_store, OFF_FILE_MAPPING, mapping_store);
    wr64(file_a_store, OFF_FILE_REF, 7);
    wrptr(file_b_store, OFF_FILE_OP, fops_store);
    wrptr(file_b_store, OFF_FILE_MAPPING, mapping_store);
    wr64(file_b_store, OFF_FILE_REF, 11);

    memset(arg_bytes, 'A', sizeof(arg_bytes));
    memset(env_bytes, 'E', sizeof(env_bytes));
    memcpy(arg_bytes, "argv-one\0tail", 13);
    memcpy(env_bytes, "env-one\0tail", 12);
    arg_available = 64;
    env_available = 64;
}

static void finish_report(void)
{
    append_events();
}

static unsigned long first_difference(const char *a, const char *b)
{
    unsigned long i = 0;
    while (a[i] && b[i] && a[i] == b[i])
        i++;
    return i;
}

typedef void (*scenario_fn_t)(int impl);

static void run_diff(const char *name, scenario_fn_t fn)
{
    size_t oracle_len;
    unsigned long pos;
    int pre_kmalloc_fail = kmalloc_fail_after;
    int pre_kvmalloc_fail = kvmalloc_fail_after;
    int pre_vmalloc_fail = vmalloc_fail_after;
    size_t pre_copy_uncopied = copy_uncopied;
    bool pre_copy_never = copy_never_copies;

    reset_environment();
    kmalloc_fail_after = pre_kmalloc_fail;
    kvmalloc_fail_after = pre_kvmalloc_fail;
    vmalloc_fail_after = pre_vmalloc_fail;
    copy_uncopied = pre_copy_uncopied;
    copy_never_copies = pre_copy_never;
    fn(0);
    finish_report();
    oracle_len = report_len + 1;
    require_true(oracle_len <= sizeof(oracle_report), "oracle report capacity");
    memcpy(oracle_report, report_buf, oracle_len);

    reset_environment();
    kmalloc_fail_after = pre_kmalloc_fail;
    kvmalloc_fail_after = pre_kvmalloc_fail;
    vmalloc_fail_after = pre_vmalloc_fail;
    copy_uncopied = pre_copy_uncopied;
    copy_never_copies = pre_copy_never;
    fn(1);
    finish_report();

    diff_checks++;
    if (strcmp(oracle_report, report_buf) != 0) {
        failures++;
        pos = first_difference(oracle_report, report_buf);
        fprintf(stderr, "DIFF FAIL: %s first-byte=%lu\n", name, pos);
        fprintf(stderr, "oracle context: %.240s\n", oracle_report + (pos > 120 ? pos - 120 : 0));
        fprintf(stderr, "rust context:   %.240s\n", report_buf + (pos > 120 ? pos - 120 : 0));
    }
    cleanup_allocations();
    if (strcmp(oracle_report, report_buf) == 0)
        printf("PASS %s\n", name);
}

/* -------------------------------------------------------------------------
 * metadata constructors used by folio, snapshot, and mmap scenarios
 * ------------------------------------------------------------------------- */

static void init_folio(unsigned long pfn, unsigned int order, unsigned long flags,
                       void *mapping, int refcount)
{
    void *head = page_ptr(pfn);
    unsigned long i;

    memset(head, 0, FOLIO_META_SIZE);
    wr64(head, OFF_PAGE_FLAGS, flags | (order ? PG_HEAD_MASK_C : 0));
    wrptr(head, OFF_PAGE_MAPPING, mapping);
    wr32(head, OFF_PAGE_REFCOUNT, (uint32_t)refcount);
    wr8(head, OFF_FOLIO_ORDER_BYTE, (uint8_t)order);
    for (i = 1; i < (1UL << order); i++) {
        void *tail = page_ptr(pfn + i);
        memset(tail, 0, PAGE_META_SIZE);
        wr64(tail, OFF_PAGE_COMPOUND_INFO, (uint64_t)(uintptr_t)head | 1UL);
        wrptr(tail, OFF_PAGE_MAPPING, mapping);
        wr32(tail, OFF_PAGE_REFCOUNT, 1);
    }
}

static void fill_page_content(unsigned long pfn, unsigned int seed)
{
    unsigned char *p = direct_ptr(pfn);
    for (size_t i = 0; i < PAGE_SIZE_C; i++)
        p[i] = (unsigned char)(seed + i * 13U + (i >> 5));
}

static unsigned long advance_pte_value(unsigned long pte, unsigned long nr)
{
    if (pte && !(pte & PTE_PRESENT_C))
        return pte - (nr << 12);
    return pte + (nr << 12);
}

static unsigned long clear_pte_ignored(unsigned long pte)
{
    unsigned long cond = (~pte >> 1) & 1;
    pte |= ((pte >> 6) & cond) << 58;
    pte &= ~(cond << 6);
    pte &= ~PTE_ACCESSED_C;
    return pte;
}

static void report_vma_state(const char *prefix)
{
    reportf("%s start=%lx end=%lx prot=%lx flags=%lx pgoff=%lx filetag=%lld priv=%llx\n",
            prefix, rd64(vma_store, OFF_VMA_START), rd64(vma_store, OFF_VMA_END),
            rd64(vma_store, OFF_VMA_PAGE_PROT), rd64(vma_store, OFF_VMA_FLAGS),
            rd64(vma_store, OFF_VMA_PGOFF), ptr_tag(rdptr(vma_store, OFF_VMA_FILE)),
            (unsigned long long)rd64(vma_store, OFF_VMA_PRIVATE));
}

static void report_desc_state(const char *prefix)
{
    reportf("%s mm=%lld file=%lld start=%lx end=%lx pgoff=%lx vmfile=%lld flags=%lx prot=%lx ops=%lld priv=%llx type=%u err=%x hide=%u hash=%016lx\n",
            prefix, ptr_tag(rdptr(desc_store, OFF_DESC_MM)),
            ptr_tag(rdptr(desc_store, OFF_DESC_FILE)),
            rd64(desc_store, OFF_DESC_START), rd64(desc_store, OFF_DESC_END),
            rd64(desc_store, OFF_DESC_PGOFF),
            ptr_tag(rdptr(desc_store, OFF_DESC_VM_FILE)),
            rd64(desc_store, OFF_DESC_VMA_FLAGS), rd64(desc_store, OFF_DESC_PAGE_PROT),
            ptr_tag(rdptr(desc_store, OFF_DESC_VM_OPS)),
            (unsigned long long)rd64(desc_store, OFF_DESC_PRIVATE),
            rd32(desc_store, OFF_DESC_ACTION + OFF_ACTION_TYPE),
            rd32(desc_store, OFF_DESC_ACTION + OFF_ACTION_ERROR_OVERRIDE),
            rd8(desc_store, OFF_DESC_ACTION + OFF_ACTION_HIDE_BYTE) & 1,
            hash_bytes(desc_store, DESC_BYTES));
}

/* mmap callbacks driven by the exact object machine code. */
static int mapped_result;
static bool mapped_mutates_private;
static void *mapped_new_private;

static int harness_vma_mapped(unsigned long start, unsigned long end,
                              unsigned long pgoff, const void *file,
                              void **private_data)
{
    record_event(60, (int64_t)start, (int64_t)end, (int64_t)pgoff);
    record_event(60, ptr_tag(file), private_data != NULL, mapped_result);
    if (mapped_mutates_private)
        *private_data = mapped_new_private;
    return mapped_result;
}

static int prepare_hook_result;
static unsigned int prepare_hook_type;
static int prepare_hook_error_override;
static bool prepare_hook_hide;
static bool prepare_hook_mutates;
static bool prepare_hook_replaces_file;

static int harness_mmap_prepare(void *desc)
{
    unsigned char *action = (unsigned char *)desc + OFF_DESC_ACTION;
    record_event(61, ptr_tag(desc), (int64_t)rd64(desc, OFF_DESC_START),
                 (int64_t)rd64(desc, OFF_DESC_END));
    if (prepare_hook_mutates) {
        wr32(action, OFF_ACTION_TYPE, prepare_hook_type);
        wr32(action, OFF_ACTION_ERROR_OVERRIDE, (uint32_t)prepare_hook_error_override);
        wr8(action, OFF_ACTION_HIDE_BYTE, prepare_hook_hide ? 1 : 0);
        wr64(action, 0, 0x500000);
        wr64(action, 8, 0x123);
        wr64(action, 16, 0x3000);
        wr64(action, 24, 0x4567);
        wrptr(desc, OFF_DESC_PRIVATE, (void *)(uintptr_t)0xbeef0000UL);
        if (prepare_hook_replaces_file)
            wrptr(desc, OFF_DESC_VM_FILE, fileb());
    }
    return prepare_hook_result;
}

/* -------------------------------------------------------------------------
 * string and memory duplication scenarios
 * ------------------------------------------------------------------------- */

#define PICK(name) ((impl) ? name : oracle_##name)

static char string_input[1024];
static unsigned char binary_input[1024];
static unsigned char user_input[1024];
static int sc_mode;
static size_t sc_len;
static size_t sc_count;
static size_t sc_elemsz;
static unsigned int sc_gfp;
static long sc_long;
static unsigned long sc_ul_a;
static unsigned long sc_ul_b;
static unsigned long sc_ul_c;
static int sc_int_a;
static bool sc_bool;

static void setup_string_mode(void)
{
    memset(string_input, 0, sizeof(string_input));
    switch (sc_mode) {
    case 1:
        string_input[0] = '\0';
        break;
    case 2:
        strcpy(string_input, "hello harness world");
        break;
    case 3:
        memset(string_input, 'x', 700);
        string_input[133] = '\0';
        memset(string_input + 134, 'y', 200);
        break;
    case 4:
        memset(string_input, 'z', 900);
        string_input[900] = '\0';
        break;
    default:
        break;
    }
}

static void sc_kstrdup_case(int impl)
{
    char *ret;
    setup_string_mode();
    ret = PICK(kstrdup)(sc_mode == 0 ? NULL : string_input, sc_gfp);
    reportf("mode=%d ret=", sc_mode);
    report_cstring_value("value", ret);
    silent_release(ret);
}

static void sc_kstrdup_const_case(int impl)
{
    const char *input;
    const char *ret;

    if (sc_mode == 0)
        input = harness_rodata_string;
    else {
        strcpy(string_input, "heap-const-test");
        input = string_input;
    }
    ret = PICK(kstrdup_const)(input, sc_gfp);
    reportf("mode=%d sameclass=%d ", sc_mode, ret == input);
    report_cstring_value("value", ret);
    if (ret != input)
        silent_release((void *)ret);
}

static void sc_kstrndup_case(int impl)
{
    char *ret;
    setup_string_mode();
    ret = PICK(kstrndup)(sc_mode == 0 ? NULL : string_input, sc_len, sc_gfp);
    reportf("mode=%d max=%zu ", sc_mode, sc_len);
    report_cstring_value("value", ret);
    silent_release(ret);
}

static void sc_kmemdup_case(int impl)
{
    void *ret;
    for (size_t i = 0; i < sizeof(binary_input); i++)
        binary_input[i] = (unsigned char)(i * 31U + 7U);
    ret = PICK(kmemdup_noprof)(binary_input, sc_len, sc_gfp);
    reportf("len=%zu gfp=%x ", sc_len, sc_gfp);
    report_ptr_value("value", ret, 256);
    silent_release(ret);
}

static void sc_kmemdup_array_case(int impl)
{
    void *ret;
    for (size_t i = 0; i < sizeof(binary_input); i++)
        binary_input[i] = (unsigned char)(i * 17U + 3U);
    ret = PICK(kmemdup_array)(binary_input, sc_count, sc_elemsz, sc_gfp);
    reportf("count=%zx elemsz=%zx ", sc_count, sc_elemsz);
    report_ptr_value("value", ret, 256);
    silent_release(ret);
}

static void sc_kvmemdup_case(int impl)
{
    void *ret;
    for (size_t i = 0; i < sizeof(binary_input); i++)
        binary_input[i] = (unsigned char)(255U - i);
    ret = PICK(kvmemdup)(binary_input, sc_len, sc_gfp);
    reportf("len=%zu gfp=%x ", sc_len, sc_gfp);
    report_ptr_value("value", ret, 256);
    silent_release(ret);
}

static void sc_kmemdup_nul_case(int impl)
{
    void *ret;
    memset(binary_input, 'q', sizeof(binary_input));
    binary_input[3] = 0;
    ret = PICK(kmemdup_nul)(sc_mode == 0 ? NULL : (char *)binary_input, sc_len, sc_gfp);
    reportf("null=%d len=%zu ", sc_mode == 0, sc_len);
    report_ptr_value("value", ret, 128);
    if (ret && !is_err_value_ptr(ret) && (uintptr_t)ret != ZERO_SIZE_PTR_VALUE)
        reportf("terminator=%u\n", ((unsigned char *)ret)[sc_len]);
    silent_release(ret);
}

static void sc_kfree_const_case(int impl)
{
    void *mem = NULL;

    if (sc_mode != 0) {
        mem = alloc_common(64, 1, NULL);
        memset(mem, 'K', 64);
    }
    reportf("mode=%d\n", sc_mode);
    PICK(kfree_const)(sc_mode == 0 ? (const void *)harness_rodata_string : mem);
}

static void sc_init_user_buckets_case(int impl)
{
    int ret = (impl ? rust_init_user_buckets : oracle_init_user_buckets)();
    reportf("ret=%d\n", ret);
}

static void sc_memdup_user_case(int impl)
{
    void *ret;
    for (size_t i = 0; i < sizeof(user_input); i++)
        user_input[i] = (unsigned char)(i * 11U + 1U);
    copy_uncopied = sc_mode == 1 ? sc_len : 0;
    ret = PICK(memdup_user)(user_input, sc_len);
    reportf("mode=%d len=%zu ", sc_mode, sc_len);
    report_ptr_value("value", ret, 128);
    silent_release(ret);
}

static void sc_vmemdup_user_case(int impl)
{
    void *ret;
    for (size_t i = 0; i < sizeof(user_input); i++)
        user_input[i] = (unsigned char)(i * 5U + 9U);
    copy_uncopied = sc_mode == 1 ? sc_len : 0;
    ret = PICK(vmemdup_user)(user_input, sc_len);
    reportf("mode=%d len=%zu ", sc_mode, sc_len);
    report_ptr_value("value", ret, 128);
    silent_release(ret);
}

static void sc_memdup_user_nul_case(int impl)
{
    void *ret;
    memset(user_input, 'u', sizeof(user_input));
    copy_uncopied = sc_mode == 1 ? sc_len : 0;
    ret = PICK(memdup_user_nul)(user_input, sc_len);
    reportf("mode=%d len=%zu ", sc_mode, sc_len);
    report_ptr_value("value", ret, 128);
    if (ret && !is_err_value_ptr(ret) && (uintptr_t)ret != ZERO_SIZE_PTR_VALUE)
        reportf("terminator=%u\n", ((unsigned char *)ret)[sc_len]);
    silent_release(ret);
}

static void sc_strndup_user_case(int impl)
{
    char *ret;
    memset(user_input, 's', sizeof(user_input));
    user_input[sc_len < sizeof(user_input) ? sc_len : sizeof(user_input) - 1] = 0;
    kmalloc_caller_class_only = true;
    ret = PICK(strndup_user)((char *)user_input, sc_long);
    kmalloc_caller_class_only = false;
    reportf("nulat=%zu n=%ld ", sc_len, sc_long);
    report_cstring_value("value", ret);
    silent_release(ret);
}

/* -------------------------------------------------------------------------
 * VMA, randomization, locked-vm, and vm_mmap scenarios
 * ------------------------------------------------------------------------- */

static void sc_vma_stack_case(int impl)
{
    int ret;
    wr64(task_stack_store, OFF_KSTK_ESP, sc_ul_b);
    wr64(vma_store, OFF_VMA_START, sc_ul_a);
    wr64(vma_store, OFF_VMA_END, sc_ul_a + 0x4000);
    ret = PICK(vma_is_stack_for_current)(vma_store);
    reportf("vma=%lx esp=%lx ret=%d\n", sc_ul_a, sc_ul_b, ret);
}

static void sc_vma_set_file_case(int impl)
{
    wrptr(vma_store, OFF_VMA_FILE, sc_mode == 2 ? NULL : filea());
    reportf("before oldref=%lu newref=%lu\n", rd64(file_a_store, OFF_FILE_REF),
            rd64(file_b_store, OFF_FILE_REF));
    PICK(vma_set_file)(vma_store, sc_mode == 1 ? filea() : fileb());
    reportf("after filetag=%lld oldref=%lu newref=%lu\n",
            ptr_tag(rdptr(vma_store, OFF_VMA_FILE)), rd64(file_a_store, OFF_FILE_REF),
            rd64(file_b_store, OFF_FILE_REF));
}

static void sc_randomize_stack_top_case(int impl)
{
    unsigned long ret;
    wr32(task_store, OFF_TASK_FLAGS, sc_bool ? PF_RANDOMIZE_C : 0);
    ret = PICK(randomize_stack_top)(sc_ul_a);
    reportf("pf=%d input=%lx ret=%lx\n", sc_bool, sc_ul_a, ret);
}

static void sc_randomize_page_case(int impl)
{
    unsigned long ret = PICK(randomize_page)(sc_ul_a, sc_ul_b);
    reportf("start=%lx end=%lx ret=%lx\n", sc_ul_a, sc_ul_b, ret);
}

static void sc_account_locked_case(int impl)
{
    int ret;
    wr64(mm_store + OFF_MM_LOCKED_VM, 0, sc_ul_b);
    wr64(mm_store + OFF_MM_TOTAL_VM, 0, sc_ul_c);
    wr64(signal_store, OFF_SIGNAL_RLIM + RLIMIT_MEMLOCK_C * 0x10UL, 0x20000UL);
    wr64(signal_store, OFF_SIGNAL_RLIM + RLIMIT_MEMLOCK_C * 0x10UL + 8, 0);
    ret = PICK(__account_locked_vm)(mm_store, sc_ul_a, sc_bool, task_store, sc_int_a != 0);
    reportf("pages=%lu locked_before=%lu total=%lu inc=%d ret=%d locked_after=%lu total_after=%lu seq=%lu\n",
            sc_ul_a, sc_ul_b, sc_ul_c, sc_bool, ret,
            rd64(mm_store, OFF_MM_LOCKED_VM), rd64(mm_store, OFF_MM_TOTAL_VM),
            rd64(mm_store, OFF_MM_LOCK_SEQ));
}

static void sc_account_locked_outer_case(int impl)
{
    int ret;
    wr64(signal_store, OFF_SIGNAL_RLIM + RLIMIT_MEMLOCK_C * 0x10UL, 0x20000UL);
    wr64(mm_store + OFF_MM_TOTAL_VM, 0, 8);
    if (sc_mode == 3)
        wr32(mm_store, OFF_MM_LOCK_SEQ, 0xfffffffeU);
    ret = PICK(account_locked_vm)(sc_mode == 1 ? NULL : mm_store, sc_ul_a, sc_bool);
    reportf("nullmm=%d pages=%lu inc=%d ret=%d locked=%lu total=%lu seq=%lx\n",
            sc_mode, sc_ul_a, sc_bool, ret, rd64(mm_store, OFF_MM_LOCKED_VM),
            rd64(mm_store, OFF_MM_TOTAL_VM), rd64(mm_store, OFF_MM_LOCK_SEQ));
}

static void sc_vm_mmap_pgoff_case(int impl)
{
    unsigned long ret;
    down_write_killable_result = sc_mode == 1 ? -EINTR_C : 0;
    do_mmap_result = sc_mode == 2 ? (unsigned long)-ENOMEM_C : 0x30000000UL + sc_ul_a;
    do_mmap_populate = sc_mode == 3 ? 0x2000 : 0;
    ret = PICK(vm_mmap_pgoff)(sc_bool ? filea() : NULL, sc_ul_a, sc_ul_b,
                              3, 0x10, sc_ul_c);
    reportf("mode=%d addr=%lx len=%lx pgoff=%lx ret=%lx populate=%lu seq=%lx\n",
            sc_mode, sc_ul_a, sc_ul_b, sc_ul_c, ret, do_mmap_populate,
            rd64(mm_store, OFF_MM_LOCK_SEQ));
}

static void sc_vm_mmap_case(int impl)
{
    unsigned long ret;
    do_mmap_result = 0x30000000UL;
    do_mmap_populate = 0;
    ret = PICK(vm_mmap)(sc_bool ? filea() : NULL, sc_ul_a, sc_ul_b,
                        3, 0x10, sc_ul_c);
    reportf("addr=%lx len=%lx offset=%lx ret=%lx\n", sc_ul_a, sc_ul_b, sc_ul_c, ret);
}

/* -------------------------------------------------------------------------
 * vmalloc array scenarios
 * ------------------------------------------------------------------------- */

typedef void *(*array_fn_t)(size_t, size_t, unsigned int);

static void sc_vmalloc_array_case(int impl)
{
    array_fn_t fn;
    void *ret;

    switch (sc_mode) {
    case 0: fn = PICK(__vmalloc_array_noprof); break;
    case 1: fn = PICK(vmalloc_array_noprof); break;
    case 2: fn = PICK(__vcalloc_noprof); break;
    default: fn = PICK(vcalloc_noprof); break;
    }
    ret = fn(sc_count, sc_elemsz, sc_gfp);
    reportf("mode=%d count=%zx elemsz=%zx gfp=%x ", sc_mode, sc_count, sc_elemsz, sc_gfp);
    report_ptr_value("value", ret, 64);
    silent_release(ret);
}

/* -------------------------------------------------------------------------
 * folio mapping/copy/memcmp, snapshot, and PTE-batch scenarios
 * ------------------------------------------------------------------------- */

static void sc_folio_anon_vma_case(int impl)
{
    unsigned long encoded = sc_ul_a;
    void *ret;
    init_folio(40, sc_mode == 1 ? 2 : 0, 0, (void *)(uintptr_t)encoded, 1);
    ret = PICK(folio_anon_vma)(page_ptr(40));
    reportf("mode=%d encoded=%lx ret=%llx\n", sc_mode, encoded,
            (unsigned long long)(uintptr_t)ret);
}

static void sc_folio_mapping_case(int impl)
{
    void *ret;
    void *f = page_ptr(41);
    uint32_t type = 0;

    init_folio(41, 1, 0, (void *)(uintptr_t)sc_ul_a, 1);
    if (sc_mode == 1) {
        type = (uint32_t)PGTY_SLAB_C << 24;
        wr32(f, OFF_PAGE_TYPE, type);
    } else if (sc_mode == 2) {
        type = (uint32_t)PGTY_BUDDY_C << 24;
        wr32(f, OFF_PAGE_TYPE, type);
    }
    ret = PICK(folio_mapping)(f);
    reportf("mode=%d input=%lx ret=%llx type=%x\n", sc_mode, sc_ul_a,
            (unsigned long long)(uintptr_t)ret, type);
}

static void sc_folio_copy_case(int impl)
{
    unsigned int order = (unsigned int)sc_mode;
    unsigned long dst_pfn = 64;
    unsigned long src_pfn = 80;
    uint64_t before;

    init_folio(dst_pfn, order, 0, NULL, 1);
    init_folio(src_pfn, order, 0, NULL, 1);
    for (unsigned long i = 0; i < (1UL << order); i++)
        fill_page_content(src_pfn + i, 20 + (unsigned int)i);
    before = hash_bytes(direct_ptr(dst_pfn), PAGE_SIZE_C << order);
    PICK(folio_copy)(page_ptr(dst_pfn), page_ptr(src_pfn));
    reportf("order=%u before=%016lx after=%016lx expect=%016lx\n", order, before,
            hash_bytes(direct_ptr(dst_pfn), PAGE_SIZE_C << order),
            hash_bytes(direct_ptr(src_pfn), PAGE_SIZE_C << order));
}

static void sc_folio_mc_copy_case(int impl)
{
    unsigned int order = (unsigned int)(sc_mode & 3);
    unsigned long dst_pfn = 96;
    unsigned long src_pfn = 112;
    unsigned int ret;

    copy_mc_fail_count = sc_mode >= 4 ? 1 : 0;
    init_folio(dst_pfn, order, 0, NULL, 1);
    init_folio(src_pfn, order, 0, NULL, 1);
    for (unsigned long i = 0; i < (1UL << order); i++)
        fill_page_content(src_pfn + i, 70 + (unsigned int)i);
    ret = PICK(folio_mc_copy)(page_ptr(dst_pfn), page_ptr(src_pfn));
    reportf("mode=%d ret=%u dsthash=%016lx srchash=%016lx\n", sc_mode, ret,
            hash_bytes(direct_ptr(dst_pfn), PAGE_SIZE_C << order),
            hash_bytes(direct_ptr(src_pfn), PAGE_SIZE_C << order));
}

static void sc_memcmp_pages_case(int impl)
{
    int ret;
    unsigned long pfn_a = 128;
    unsigned long pfn_b = 129;

    init_folio(pfn_a, 0, 0, NULL, 1);
    init_folio(pfn_b, 0, 0, NULL, 1);
    fill_page_content(pfn_a, 5);
    fill_page_content(pfn_b, 5);
    if (sc_mode == 1)
        ((unsigned char *)direct_ptr(pfn_b))[0] ^= 1;
    else if (sc_mode == 2)
        ((unsigned char *)direct_ptr(pfn_b))[2048] ^= 2;
    else if (sc_mode == 3)
        ((unsigned char *)direct_ptr(pfn_b))[4095] ^= 3;
    ret = PICK(memcmp_pages)(page_ptr(pfn_a), page_ptr(pfn_b));
    reportf("mode=%d ret=%d\n", sc_mode, ret);
}

static void sc_snapshot_page_case(int impl)
{
    static unsigned char ps_store[PS_BYTES] __attribute__((aligned(64)));
    unsigned int order = (unsigned int)(sc_mode & 3);
    unsigned long pfn = 160;
    unsigned long index = sc_ul_a;
    void *page;
    void *head;

    memset(ps_store, 0xa5, sizeof(ps_store));
    init_folio(pfn, order, 0, NULL, 5);
    head = page_ptr(pfn);
    if (sc_mode >= 8) {
        page = page_ptr(pfn + (index < (1UL << order) ? index : 0));
    } else if (sc_mode >= 4) {
        /* Directly pass the head while asking for a nonzero folio index. */
        page = head;
    } else {
        page = page_ptr(pfn + (index < (1UL << order) ? index : 0));
    }
    wr32(head, OFF_PAGE_TYPE, sc_bool ? ((uint32_t)PGTY_BUDDY_C << 24) : 0);
    free_buddy_result = sc_bool ? 1 : 0;
    if (sc_int_a)
        wr64(head, OFF_PAGE_REFCOUNT - 4, 1UL << sc_int_a); /* unused perturbation guard */
    PICK(snapshot_page)(ps_store, page);
    reportf("mode=%d idx=%lu foliohash=%016lx pagehash=%016lx pfn=%lx outidx=%lx flags=%lx faith=%lu\n",
            sc_mode, index, hash_bytes(ps_store + OFF_PS_FOLIO, FOLIO_META_SIZE),
            hash_bytes(ps_store + OFF_PS_PAGE, PAGE_META_SIZE),
            rd64(ps_store, OFF_PS_PFN), rd64(ps_store, OFF_PS_IDX),
            rd64(ps_store, OFF_PS_FLAGS), rd64(ps_store, OFF_PS_FLAGS) & PAGE_SNAPSHOT_FAITHFUL_C);
}

static void setup_pte_case(void)
{
    static unsigned long pte_table[128];
    unsigned int order = 4;
    unsigned long folio_pfn = 256;
    unsigned int start_idx = (unsigned int)(sc_mode % 5);
    unsigned long base_flags;
    unsigned long first;
    unsigned long cur;
    unsigned int entries = 40;
    unsigned int perturb = (unsigned int)((sc_mode / 5) % 5);
    unsigned long pfn;

    memset(pte_table, 0, sizeof(pte_table));
    init_folio(folio_pfn, order, 0, NULL, 2);
    base_flags = PTE_PRESENT_C | (1UL << 3) | (1UL << 4) | (1UL << 8) |
                 ((unsigned long)(sc_mode & 3) << 9) | (1UL << 63);
    if (perturb == 3)
        base_flags &= ~PTE_PRESENT_C;
    pfn = folio_pfn + start_idx;
    first = (pfn << 12) | base_flags;
    if (!(base_flags & PTE_PRESENT_C)) {
        /* Invert only the PFN field, as x86 protnone encoding does. */
        unsigned long pfnmask = ((1UL << 40) - 1) << 12;
        first = (first & ~pfnmask) | (~first & pfnmask);
    }
    cur = first;
    for (unsigned int i = 0; i < entries; i++) {
        unsigned long val = cur;
        if (perturb == 1 && i > 0)
            val ^= PTE_DIRTY_C | PTE_RW_C | PTE_ACCESSED_C;
        if (perturb == 2 && i == 7)
            val ^= 1UL << 4;
        if (perturb == 4 && i == 11)
            val ^= PTE_DIRTY_C;
        pte_table[i] = val;
        cur = advance_pte_value(cur, 1);
    }
    memcpy(direct_ptr(500), pte_table, sizeof(pte_table));
    sc_ul_a = first;
    sc_ul_b = (unsigned long)(uintptr_t)direct_ptr(500);
    sc_ul_c = folio_pfn;
}

static void sc_folio_pte_batch_case(int impl)
{
    unsigned int ret;
    setup_pte_case();
    ret = PICK(folio_pte_batch)(page_ptr(sc_ul_c), (void *)(uintptr_t)sc_ul_b,
                                sc_ul_a, 21);
    reportf("case=%d ret=%u first=%lx clearfirst=%lx\n", sc_mode, ret, sc_ul_a,
            clear_pte_ignored(sc_ul_a));
}

/* -------------------------------------------------------------------------
 * overcommit accounting and command-line scenarios
 * ------------------------------------------------------------------------- */

static void set_overcommit_state(int impl, int policy, unsigned long kbytes,
                                 int ratio, unsigned long admin, unsigned long user,
                                 int64_t committed)
{
    if (impl == 0) {
        oracle_sysctl_overcommit_memory = policy;
        oracle_sysctl_overcommit_kbytes = kbytes;
        oracle_sysctl_overcommit_ratio = ratio;
        oracle_sysctl_admin_reserve_kbytes = admin;
        oracle_sysctl_user_reserve_kbytes = user;
        wr64(oracle_vm_committed_as, 8, (uint64_t)committed);
    } else {
        sysctl_overcommit_memory = policy;
        rust_sysctl_overcommit_kbytes = kbytes;
        rust_sysctl_overcommit_ratio = ratio;
        sysctl_admin_reserve_kbytes = admin;
        sysctl_user_reserve_kbytes = user;
        wr64(vm_committed_as, 8, (uint64_t)committed);
    }
}

static int64_t committed_after(int impl)
{
    return (int64_t)rd64(impl == 0 ? oracle_vm_committed_as : vm_committed_as, 8);
}

static void sc_vm_commit_limit_case(int impl)
{
    unsigned long ret;
    _totalram_pages = sc_ul_b;
    set_overcommit_state(impl, 0, sc_ul_a, sc_int_a, 8192, 131072, 0);
    ret = PICK(vm_commit_limit)();
    reportf("kbytes=%lu totalram=%lu ratio=%d ret=%lu\n", sc_ul_a, sc_ul_b, sc_int_a, ret);
}

static void sc_vm_memory_committed_case(int impl)
{
    int64_t ret;
    set_overcommit_state(impl, 0, 0, 50, 8192, 131072, (int64_t)sc_ul_a);
    ret = PICK(vm_memory_committed)();
    reportf("seed=%lu ret=%lld\n", sc_ul_a, (long long)ret);
}

static void sc_vm_enough_case(int impl)
{
    int ret;
    wr64(mm_store + OFF_MM_TOTAL_VM, 0, sc_ul_c);
    _totalram_pages = 2048;
    vm_committed_as_batch = 32;
    ratelimit_result = sc_bool ? 1 : 0;
    set_overcommit_state(impl, sc_mode, sc_ul_a, sc_int_a, 8192, 131072, 100);
    ret = PICK(__vm_enough_memory)(sc_long ? mm_store : NULL, (long)sc_ul_b,
                                   sc_bool ? 1 : 0);
    reportf("policy=%d kb=%lu ratio=%d pages=%ld total=%lu cap=%d mm=%ld ratelimit=%d ret=%d committed=%lld\n",
            sc_mode, sc_ul_a, sc_int_a, (long)sc_ul_b, sc_ul_c, sc_bool, sc_long,
            (int)ratelimit_result, ret, (long long)committed_after(impl));
}

static void sc_get_cmdline_case(int impl)
{
    static unsigned char out[512];
    int ret;
    int i;

    memset(out, 0xcc, sizeof(out));
    memset(arg_bytes, 'A', sizeof(arg_bytes));
    memset(env_bytes, 'E', sizeof(env_bytes));
    memcpy(arg_bytes, "argv-one\0tail", 13);
    memcpy(env_bytes, "env-one\0tail", 12);
    arg_available = 64;
    env_available = 64;
    for (i = 0; i < 8; i++)
        access_override[i] = -1;
    access_call_index = 0;

    wr64(mm_store + OFF_MM_ARG_START, 0, 0x100000);
    wr64(mm_store + OFF_MM_ARG_END, 0, 0x100000 + sc_ul_a);
    wr64(mm_store + OFF_MM_ENV_START, 0, 0x200000);
    wr64(mm_store + OFF_MM_ENV_END, 0, 0x200000 + sc_ul_b);
    if (sc_mode == 1)
        wrptr(task_store, OFF_TASK_MM, NULL);
    else
        wrptr(task_store, OFF_TASK_MM, mm_store);
    if (sc_mode == 2)
        wr64(mm_store + OFF_MM_ARG_END, 0, 0);
    if (sc_mode == 3)
        access_override[0] = 4;
    if (sc_mode == 4)
        arg_bytes[3] = 0;
    if (sc_mode == 5)
        access_override[0] = 2;

    ret = PICK(get_cmdline)(task_store, out, sc_int_a);
    reportf("mode=%d arglen=%lu envlen=%lu buflen=%d ret=%d outhash=%016lx first='%s'\n",
            sc_mode, sc_ul_a, sc_ul_b, sc_int_a, ret,
            hash_bytes(out, 128), out);
}

/* -------------------------------------------------------------------------
 * mem_dump/page-offline and mmap compatibility/action scenarios
 * ------------------------------------------------------------------------- */

static void sc_mem_dump_obj_case(int impl)
{
    void *obj = vma_store;

    kmem_dump_result = sc_mode == 1;
    vmalloc_dump_result = sc_mode == 2;
    is_vmalloc_result = sc_mode == 3;
    virt_valid_result = sc_mode != 5;
    if (sc_mode == 4)
        obj = NULL;
    else if (sc_mode == 5)
        obj = (void *)(uintptr_t)ZERO_SIZE_PTR_VALUE;
    reportf("mode=%d\n", sc_mode);
    PICK(mem_dump_obj)(obj);
}

typedef void (*offline_fn_t)(void);

static void sc_offline_case(int impl)
{
    offline_fn_t first = NULL, second = NULL;

    if (sc_mode == 0) {
        first = PICK(page_offline_freeze);
        second = PICK(page_offline_thaw);
    } else if (sc_mode == 1) {
        first = PICK(page_offline_begin);
        second = PICK(page_offline_end);
    } else {
        first = PICK(page_offline_freeze);
        second = PICK(page_offline_end);
    }
    first();
    second();
    reportf("mode=%d\n", sc_mode);
}

static void fill_vma_for_compat(void)
{
    wr64(vma_store, OFF_VMA_START, 0x710000);
    wr64(vma_store, OFF_VMA_END, 0x718000);
    wrptr(vma_store, OFF_VMA_MM, mm_store);
    wr64(vma_store, OFF_VMA_PAGE_PROT, 0xabcdef01UL);
    wr64(vma_store, OFF_VMA_FLAGS, 0x123456789aUL);
    wrptr(vma_store, OFF_VMA_OPS, vmops_store);
    wr64(vma_store, OFF_VMA_PGOFF, 0x321);
    wrptr(vma_store, OFF_VMA_FILE, filea());
    wrptr(vma_store, OFF_VMA_PRIVATE, (void *)(uintptr_t)0x1234000UL);
}

static void fill_desc_for_actions(unsigned int type)
{
    unsigned char *action = desc_store + OFF_DESC_ACTION;

    memset(desc_store, 0, DESC_BYTES);
    wrptr(desc_store, OFF_DESC_MM, mm_store);
    wrptr(desc_store, OFF_DESC_FILE, filea());
    wr64(desc_store, OFF_DESC_START, 0x710000);
    wr64(desc_store, OFF_DESC_END, 0x718000);
    wr64(desc_store, OFF_DESC_PGOFF, 0x77);
    wrptr(desc_store, OFF_DESC_VM_FILE, filea());
    wr64(desc_store, OFF_DESC_VMA_FLAGS, 0x9911);
    wr64(desc_store, OFF_DESC_PAGE_PROT, 0x2288);
    wrptr(desc_store, OFF_DESC_VM_OPS, vmops_store);
    wrptr(desc_store, OFF_DESC_PRIVATE, (void *)(uintptr_t)0x1234000UL);
    wr64(action, 0, 0x500000);
    wr64(action, 8, 0x123);
    wr64(action, 16, 0x3000);
    wr64(action, 24, 0x4567);
    wr32(action, OFF_ACTION_TYPE, type);
    wr32(action, OFF_ACTION_ERROR_OVERRIDE, 0);
    wr8(action, OFF_ACTION_HIDE_BYTE, 0);
}

static void sc_compat_set_desc_case(int impl)
{
    fill_vma_for_compat();
    memset(desc_store, 0xff, DESC_BYTES);
    PICK(compat_set_desc_from_vma)(desc_store, fileb(), vma_store);
    report_desc_state("compat-set");
}

static void sc_mmap_action_prepare_case(int impl)
{
    int ret;
    unsigned int type = (unsigned int)(sc_mode % 7);
    int err_over = 0;

    if (sc_mode >= 7) {
        static const int values[5] = { 1, -1, -4095, -4096, 0 };
        err_over = values[(sc_mode - 7) % 5];
        type = MMAP_NOTHING_C;
    }
    fill_desc_for_actions(type);
    wr32(desc_store, OFF_DESC_ACTION + OFF_ACTION_ERROR_OVERRIDE, (uint32_t)err_over);
    remap_prepare_result = sc_long == 1 ? -EINVAL_C : 0;
    simple_ioremap_result = sc_long == 2 ? -ENOMEM_C : 0;
    map_kernel_prepare_result = sc_long == 3 ? -EFAULT_C : 0;
    ret = PICK(mmap_action_prepare)(desc_store);
    reportf("mode=%d type=%u errin=%x ret=%d ", sc_mode, type, err_over, ret);
    report_desc_state("desc");
}

static void sc_mmap_action_complete_case(int impl)
{
    int ret;
    unsigned int type = (unsigned int)(sc_mode % 6);
    unsigned char *action = desc_store + OFF_DESC_ACTION;

    fill_vma_for_compat();
    fill_desc_for_actions(type);
    wr8(action, OFF_ACTION_HIDE_BYTE, sc_mode >= 12 ? 1 : 0);
    wr32(action, OFF_ACTION_ERROR_OVERRIDE,
         sc_mode >= 18 ? (uint32_t)-EINTR_C : 0);
    wrptr(vmops_store, OFF_VMOPS_MAPPED,
          sc_long == 2 ? NULL : (void *)(uintptr_t)harness_vma_mapped);
    mapped_result = sc_long == 1 ? -EINVAL_C : 0;
    mapped_mutates_private = sc_int_a != 0;
    mapped_new_private = (void *)(uintptr_t)0xfeed0000UL;
    remap_complete_result = sc_long == 3 ? -ENOMEM_C : 0;
    map_kernel_complete_result = sc_long == 4 ? -EFAULT_C : 0;
    ret = PICK(mmap_action_complete)(vma_store, action, sc_bool);
    reportf("mode=%d type=%u compat=%d mappedmode=%ld ret=%d hide=%u ",
            sc_mode, type, sc_bool, sc_long, ret,
            rd8(action, OFF_ACTION_HIDE_BYTE) & 1);
    report_vma_state("vma");
}

static void sc_compat_vma_case(int impl)
{
    int ret;

    fill_vma_for_compat();
    prepare_hook_result = sc_long;
    prepare_hook_mutates = sc_mode != 0;
    prepare_hook_type = (unsigned int)(sc_mode % 5);
    prepare_hook_error_override = sc_mode == 5 ? -EINTR_C : 0;
    prepare_hook_hide = (sc_mode & 1) != 0;
    prepare_hook_replaces_file = sc_mode >= 6;
    wrptr(fops_store, OFF_FOP_MMAP_PREPARE, (void *)(uintptr_t)harness_mmap_prepare);
    remap_prepare_result = 0;
    remap_complete_result = sc_long == 2 ? -ENOMEM_C : 0;
    map_kernel_prepare_result = 0;
    map_kernel_complete_result = 0;
    simple_ioremap_result = 0;
    mapped_result = sc_long == 3 ? -EINVAL_C : 0;
    mapped_mutates_private = sc_mode == 3;
    mapped_new_private = (void *)(uintptr_t)0xfeed0000UL;
    wrptr(vmops_store, OFF_VMOPS_MAPPED, (void *)(uintptr_t)harness_vma_mapped);

    if (sc_bool) {
        fill_desc_for_actions(MMAP_NOTHING_C);
        ret = PICK(__compat_vma_mmap)(desc_store, vma_store);
    } else {
        ret = PICK(compat_vma_mmap)(filea(), vma_store);
    }
    reportf("mode=%d direct=%d hookret=%ld ret=%d refs=%lu/%lu ",
            sc_mode, sc_bool, sc_long, ret,
            rd64(file_a_store, OFF_FILE_REF), rd64(file_b_store, OFF_FILE_REF));
    report_vma_state("vma");
    report_desc_state("desc");
}

/* -------------------------------------------------------------------------
 * test matrix and main
 * ------------------------------------------------------------------------- */

static void set_string_common(void)
{
    sc_mode = 0;
    sc_len = 0;
    sc_count = 0;
    sc_elemsz = 0;
    sc_gfp = GFP_KERNEL_C;
    sc_long = 0;
    sc_ul_a = 0;
    sc_ul_b = 0;
    sc_ul_c = 0;
    sc_int_a = 0;
    sc_bool = false;
    kmalloc_fail_after = -1;
    kvmalloc_fail_after = -1;
    vmalloc_fail_after = -1;
}

static void run_strings(void)
{
    for (sc_mode = 0; sc_mode <= 4; sc_mode++) {
        sc_gfp = GFP_KERNEL_C | (sc_mode << 4);
        run_diff("strings/kstrdup", sc_kstrdup_case);
    }
    for (sc_mode = 0; sc_mode <= 1; sc_mode++)
        run_diff("strings/kstrdup_const", sc_kstrdup_const_case);

    sc_mode = 0; sc_len = 10; run_diff("strings/kstrndup-null", sc_kstrndup_case);
    sc_mode = 2; sc_len = 5; run_diff("strings/kstrndup-shortmax", sc_kstrndup_case);
    sc_mode = 2; sc_len = 19; run_diff("strings/kstrndup-exact", sc_kstrndup_case);
    sc_mode = 2; sc_len = 500; run_diff("strings/kstrndup-longmax", sc_kstrndup_case);
    sc_mode = 4; sc_len = 100; run_diff("strings/kstrndup-bounded-long", sc_kstrndup_case);

    sc_len = 0; run_diff("memdup/kmemdup-zero", sc_kmemdup_case);
    sc_len = 1; run_diff("memdup/kmemdup-one", sc_kmemdup_case);
    sc_len = 257; run_diff("memdup/kmemdup-binary", sc_kmemdup_case);
    sc_len = 64; kmalloc_fail_after = 0; run_diff("memdup/kmemdup-allocfail", sc_kmemdup_case);
    kmalloc_fail_after = -1;

    sc_count = 8; sc_elemsz = 13; run_diff("memdup/array-normal", sc_kmemdup_array_case);
    sc_count = 0; sc_elemsz = 99; run_diff("memdup/array-zero-count", sc_kmemdup_array_case);
    sc_count = (SIZE_MAX / 2) + 1; sc_elemsz = 2; run_diff("memdup/array-overflow", sc_kmemdup_array_case);
    sc_count = 3; sc_elemsz = 0; run_diff("memdup/array-zero-elem", sc_kmemdup_array_case);

    sc_len = 0; run_diff("memdup/kvmemdup-zero", sc_kvmemdup_case);
    sc_len = 191; run_diff("memdup/kvmemdup-binary", sc_kvmemdup_case);
    sc_len = 32; kvmalloc_fail_after = 0; run_diff("memdup/kvmemdup-allocfail", sc_kvmemdup_case);
    kvmalloc_fail_after = -1;

    sc_mode = 0; sc_len = 11; run_diff("memdup/kmemdupnul-null", sc_kmemdup_nul_case);
    sc_mode = 1; sc_len = 0; run_diff("memdup/kmemdupnul-zero", sc_kmemdup_nul_case);
    sc_mode = 1; sc_len = 17; run_diff("memdup/kmemdupnul-binary", sc_kmemdup_nul_case);
    sc_mode = 1; sc_len = 17; kmalloc_fail_after = 0; run_diff("memdup/kmemdupnul-allocfail", sc_kmemdup_nul_case);
    kmalloc_fail_after = -1;

    sc_mode = 0; run_diff("memdup/kfree-const-rodata", sc_kfree_const_case);
    sc_mode = 1; run_diff("memdup/kfree-const-heap", sc_kfree_const_case);
    run_diff("memdup/init-user-buckets", sc_init_user_buckets_case);

    sc_mode = 0; sc_len = 96; run_diff("user/memdup-success", sc_memdup_user_case);
    sc_mode = 1; sc_len = 96; run_diff("user/memdup-copyfault", sc_memdup_user_case);
    sc_mode = 0; sc_len = 0; run_diff("user/memdup-zero", sc_memdup_user_case);
    sc_mode = 0; sc_len = 32; kmalloc_fail_after = 0; run_diff("user/memdup-allocfail", sc_memdup_user_case);
    kmalloc_fail_after = -1; sc_mode = 0; sc_len = (size_t)INT_MAX_C + 1; run_diff("user/memdup-intmax-overflow", sc_memdup_user_case);
    kmalloc_fail_after = -1;

    sc_mode = 0; sc_len = 128; run_diff("user/vmemdup-success", sc_vmemdup_user_case);
    sc_mode = 1; sc_len = 128; run_diff("user/vmemdup-copyfault", sc_vmemdup_user_case);
    sc_mode = 0; sc_len = 32; kvmalloc_fail_after = 0; run_diff("user/vmemdup-allocfail", sc_vmemdup_user_case);
    kvmalloc_fail_after = -1;

    sc_mode = 0; sc_len = 80; run_diff("user/memdupnul-success", sc_memdup_user_nul_case);
    sc_mode = 1; sc_len = 80; run_diff("user/memdupnul-copyfault", sc_memdup_user_nul_case);
    sc_mode = 0; sc_len = 32; kmalloc_fail_after = 0; run_diff("user/memdupnul-allocfail", sc_memdup_user_nul_case);
    kmalloc_fail_after = -1; sc_mode = 0; sc_len = (size_t)INT_MAX_C; sc_mode = 1; run_diff("user/memdupnul-intmax-copyfault", sc_memdup_user_nul_case);
    kmalloc_fail_after = -1;

    sc_len = 10; sc_long = 100; run_diff("user/strndup-normal", sc_strndup_user_case);
    sc_len = 10; sc_long = 5; run_diff("user/strndup-too-long", sc_strndup_user_case);
    sc_len = 10; sc_long = 0; run_diff("user/strndup-zero-n", sc_strndup_user_case);
    sc_len = 10; sc_long = -3; run_diff("user/strndup-negative-n", sc_strndup_user_case);
    sc_len = 511; sc_long = 600; run_diff("user/strndup-long", sc_strndup_user_case);
    sc_len = 10; sc_long = 100; kmalloc_fail_after = 0; run_diff("user/strndup-allocfail", sc_strndup_user_case);
    kmalloc_fail_after = -1;
}

static void run_vma_mm(void)
{
    static const unsigned long esp_cases[] = {
        0x6ffff000, 0x70000000, 0x70001000, 0x70003fff, 0x70004000, 0x70010000
    };
    for (size_t i = 0; i < ARRAY_SIZE(esp_cases); i++) {
        sc_ul_a = 0x70000000;
        sc_ul_b = esp_cases[i];
        run_diff("vma/is-stack", sc_vma_stack_case);
    }

    sc_mode = 0; run_diff("vma/set-file-replace", sc_vma_set_file_case);
    sc_mode = 1; run_diff("vma/set-file-same", sc_vma_set_file_case);
    sc_mode = 2; run_diff("vma/set-file-anon-input", sc_vma_set_file_case);

    sc_ul_a = 0x7fff12345000UL; sc_bool = true; run_diff("random/stack-pf", sc_randomize_stack_top_case);
    sc_bool = false; run_diff("random/stack-no-pf", sc_randomize_stack_top_case);
    sc_ul_a = 0x7fff12345678UL; sc_bool = true; run_diff("random/stack-unaligned", sc_randomize_stack_top_case);

    sc_ul_a = 0x40000000; sc_ul_b = 0x40010000; run_diff("random/page-aligned", sc_randomize_page_case);
    sc_ul_a = 0x40000123; sc_ul_b = 0x40010123; run_diff("random/page-unaligned", sc_randomize_page_case);
    sc_ul_a = 0x40000000; sc_ul_b = 0x40000000; run_diff("random/page-zero", sc_randomize_page_case);
    sc_ul_a = 0xfffffffffffff000UL; sc_ul_b = 0x1000; run_diff("random/page-overflow", sc_randomize_page_case);
    sc_ul_a = 0x40000000; sc_ul_b = 0x40001000; run_diff("random/page-onepage", sc_randomize_page_case);

    sc_ul_a = 4; sc_ul_b = 0; sc_ul_c = 10; sc_bool = true; run_diff("locked/inc-success", sc_account_locked_case);
    sc_ul_a = 20; sc_ul_b = 0; sc_ul_c = 10; sc_bool = true; run_diff("locked/inc-exceed", sc_account_locked_case);
    sc_ul_a = 20; sc_ul_b = 0; sc_ul_c = 10; sc_bool = false; run_diff("locked/dec-excess", sc_account_locked_case);
    sc_ul_a = 30; sc_ul_b = 4; sc_ul_c = 10; sc_bool = false; run_diff("locked/dec-more-than-locked", sc_account_locked_case);
    sc_ul_a = 2; sc_ul_b = 8; sc_ul_c = 9; sc_bool = true; run_diff("locked/inc-boundary", sc_account_locked_case);
    sc_ul_a = 20; sc_ul_b = 0; sc_ul_c = 10; sc_bool = true; sc_int_a = 1; run_diff("locked/inc-bypass-rlim", sc_account_locked_case);
    sc_int_a = 0;

    sc_mode = 0; sc_ul_a = 1; sc_bool = true; run_diff("locked/outer-inc", sc_account_locked_outer_case);
    sc_bool = false; run_diff("locked/outer-dec", sc_account_locked_outer_case);
    sc_mode = 1; run_diff("locked/outer-null-mm", sc_account_locked_outer_case);
    sc_mode = 0; sc_ul_a = 0; sc_bool = true; run_diff("locked/outer-zero", sc_account_locked_outer_case);
    sc_ul_a = 1; run_diff("locked/outer-repeat", sc_account_locked_outer_case);
    sc_mode = 3; run_diff("locked/outer-seqcount-wrap", sc_account_locked_outer_case);
    sc_mode = 0;

    sc_mode = 0; sc_bool = true; sc_ul_a = 0x100000; sc_ul_b = 0x4000; sc_ul_c = 7;
    run_diff("mmap/pgoff-success-nopopulate", sc_vm_mmap_pgoff_case);
    sc_mode = 3; run_diff("mmap/pgoff-success-populate", sc_vm_mmap_pgoff_case);
    sc_mode = 1; run_diff("mmap/pgoff-killable", sc_vm_mmap_pgoff_case);
    sc_mode = 2; run_diff("mmap/pgoff-error", sc_vm_mmap_pgoff_case);
    sc_mode = 0; sc_ul_b = 0; run_diff("mmap/pgoff-zero-len", sc_vm_mmap_pgoff_case);
    sc_ul_b = 0x4000; sc_bool = false; run_diff("mmap/pgoff-null-file", sc_vm_mmap_pgoff_case);

    sc_bool = true; sc_ul_a = 0x100000; sc_ul_b = 0x4000; sc_ul_c = 0;
    run_diff("mmap/wrapper-zero-offset", sc_vm_mmap_case);
    sc_ul_c = 0x2000; run_diff("mmap/wrapper-unaligned-offset", sc_vm_mmap_case);
    sc_ul_c = 0xfffff000; run_diff("mmap/wrapper-overflow-offset", sc_vm_mmap_case);
    sc_ul_b = 0; sc_ul_c = 0; run_diff("mmap/wrapper-zero-len", sc_vm_mmap_case);
}

static void run_vmalloc_arrays(void)
{
    sc_mode = 0; sc_count = 4; sc_elemsz = 8; sc_gfp = GFP_KERNEL_C; run_diff("vmalloc/__array-normal", sc_vmalloc_array_case);
    sc_mode = 1; run_diff("vmalloc/array-normal", sc_vmalloc_array_case);
    sc_mode = 2; run_diff("vmalloc/__vcalloc-normal", sc_vmalloc_array_case);
    sc_mode = 3; run_diff("vmalloc/vcalloc-normal", sc_vmalloc_array_case);
    sc_mode = 0; sc_count = 0; run_diff("vmalloc/__array-zero-n", sc_vmalloc_array_case);
    sc_mode = 0; sc_count = 4; sc_elemsz = 0; run_diff("vmalloc/__array-zero-size", sc_vmalloc_array_case);
    sc_count = (SIZE_MAX / 2) + 1; sc_elemsz = 2; run_diff("vmalloc/__array-overflow", sc_vmalloc_array_case);
    sc_count = 4; sc_elemsz = 8; vmalloc_fail_after = 0; run_diff("vmalloc/__array-allocfail", sc_vmalloc_array_case);
    vmalloc_fail_after = -1;
    sc_mode = 3; sc_gfp = GFP_KERNEL_C; run_diff("vmalloc/vcalloc-zero-flag-added", sc_vmalloc_array_case);
}

static void run_folio_cases(void)
{
    static const unsigned long anon_values[] = {
        0x12345001UL, 0x12345001UL, 0, 3, 0x12345003UL, 2
    };
    for (size_t i = 0; i < ARRAY_SIZE(anon_values); i++) {
        sc_mode = (int)(i == 1);
        sc_ul_a = anon_values[i];
        run_diff("folio/anon-vma", sc_folio_anon_vma_case);
    }

    static const struct { int mode; unsigned long mapping; } map_cases[] = {
        { 0, 0x23456000UL }, { 0, 0 }, { 0, 1 }, { 0, 3 },
        { 1, 0x23456000UL }, { 2, 0x23456000UL },
    };
    for (size_t i = 0; i < ARRAY_SIZE(map_cases); i++) {
        sc_mode = map_cases[i].mode;
        sc_ul_a = map_cases[i].mapping;
        run_diff("folio/mapping", sc_folio_mapping_case);
    }

    for (sc_mode = 0; sc_mode <= 3; sc_mode++)
        run_diff("folio/copy", sc_folio_copy_case);
    for (sc_mode = 0; sc_mode <= 7; sc_mode++)
        run_diff("folio/mc-copy", sc_folio_mc_copy_case);
    for (sc_mode = 0; sc_mode <= 3; sc_mode++)
        run_diff("folio/memcmp-pages", sc_memcmp_pages_case);

    sc_int_a = 0; sc_bool = false;
    sc_mode = 0; sc_ul_a = 0; run_diff("snapshot/small-order0", sc_snapshot_page_case);
    sc_mode = 2; sc_ul_a = 0; run_diff("snapshot/large-head-idx0", sc_snapshot_page_case);
    sc_mode = 2; sc_ul_a = 1; run_diff("snapshot/large-valid-index1", sc_snapshot_page_case);
    sc_mode = 2; sc_ul_a = 3; run_diff("snapshot/large-valid-index3", sc_snapshot_page_case);
    sc_mode = 2; sc_ul_a = 4; run_diff("snapshot/large-boundary-index", sc_snapshot_page_case);
    sc_mode = 2; sc_ul_a = 5; run_diff("snapshot/large-invalid-index", sc_snapshot_page_case);
    sc_mode = 3; sc_ul_a = 7; run_diff("snapshot/order3-last-valid", sc_snapshot_page_case);
    sc_mode = 3; sc_ul_a = 8; run_diff("snapshot/order3-boundary", sc_snapshot_page_case);
    sc_mode = 2; sc_ul_a = 2; sc_bool = true; run_diff("snapshot/buddy-flags", sc_snapshot_page_case);
    sc_bool = false;

    for (sc_mode = 0; sc_mode < 40; sc_mode++)
        run_diff("folio/pte-batch", sc_folio_pte_batch_case);
}

static void run_overcommit_cmdline(void)
{
    sc_ul_a = 8192; sc_ul_b = 2048; sc_int_a = 50; run_diff("overcommit/limit-kbytes", sc_vm_commit_limit_case);
    sc_ul_a = 0; sc_ul_b = 2048; sc_int_a = 50; run_diff("overcommit/limit-ratio", sc_vm_commit_limit_case);
    sc_ul_a = 0; sc_ul_b = 2048; sc_int_a = 0; run_diff("overcommit/limit-zero-ratio", sc_vm_commit_limit_case);
    sc_ul_a = 0; sc_ul_b = 100; sc_int_a = 75; run_diff("overcommit/limit-small-totalram", sc_vm_commit_limit_case);
    sc_ul_a = 3; sc_ul_b = 5; sc_int_a = 7; run_diff("overcommit/limit-odd", sc_vm_commit_limit_case);

    sc_ul_a = 0; run_diff("overcommit/committed-zero", sc_vm_memory_committed_case);
    sc_ul_a = 1234; run_diff("overcommit/committed-positive", sc_vm_memory_committed_case);
    sc_ul_a = (unsigned long)-99; run_diff("overcommit/committed-negative-clamped", sc_vm_memory_committed_case);

    /* GUESS: small and over-totalram requests. */
    sc_mode = 0; sc_ul_a = 0; sc_int_a = 50; sc_ul_b = 10; sc_ul_c = 100; sc_long = 1; sc_bool = true;
    run_diff("enough/guess-small", sc_vm_enough_case);
    sc_ul_b = 3000; run_diff("enough/guess-over-totalram", sc_vm_enough_case);
    sc_ul_b = (unsigned long)-5; run_diff("enough/guess-negative-pages", sc_vm_enough_case);

    /* ALWAYS: positive, large, and negative requests. */
    sc_mode = 1; sc_ul_b = 10; run_diff("enough/always-small", sc_vm_enough_case);
    sc_ul_b = 100000; run_diff("enough/always-huge", sc_vm_enough_case);
    sc_ul_b = (unsigned long)-7; run_diff("enough/always-negative", sc_vm_enough_case);

    /* NEVER: committed-space and reserve boundaries. */
    sc_mode = 2; sc_ul_a = 8192; sc_int_a = 50; sc_ul_b = 1; sc_ul_c = 0; sc_long = 1;
    run_diff("enough/never-reserve-failure", sc_vm_enough_case);
    sc_ul_a = 819200; sc_ul_b = 10; sc_ul_c = 0;
    run_diff("enough/never-success", sc_vm_enough_case);
    sc_long = 0; run_diff("enough/never-null-mm", sc_vm_enough_case);
    sc_long = 1; sc_ul_c = 400000; run_diff("enough/never-large-user-reserve", sc_vm_enough_case);
    sc_ul_b = 100000; sc_ul_c = 0; run_diff("enough/never-large-failure", sc_vm_enough_case);
    sc_ul_b = 10; sc_bool = false; run_diff("enough/never-cap-false-ratelimit-off", sc_vm_enough_case);
    sc_bool = true; sc_ul_b = (unsigned long)-3; run_diff("enough/never-negative-pages", sc_vm_enough_case);

    sc_mode = 0; sc_ul_a = 64; sc_ul_b = 64; sc_int_a = 128;
    run_diff("cmdline/normal", sc_get_cmdline_case);
    sc_int_a = 4; run_diff("cmdline-small-buffer", sc_get_cmdline_case);
    sc_int_a = 0; run_diff("cmdline-zero-buffer", sc_get_cmdline_case);
    sc_int_a = 128; sc_mode = 1; run_diff("cmdline-no-mm", sc_get_cmdline_case);
    sc_mode = 2; run_diff("cmdline-no-arg-end", sc_get_cmdline_case);
    sc_mode = 3; run_diff("cmdline-partial-arg-copy", sc_get_cmdline_case);
    sc_mode = 4; run_diff("cmdline-embedded-nul-no-fallback", sc_get_cmdline_case);
    sc_mode = 5; run_diff("cmdline-overwritten-fallback-env", sc_get_cmdline_case);
    sc_mode = 0; sc_ul_a = 2; sc_int_a = 128; run_diff("cmdline-short-range", sc_get_cmdline_case);
}

static void run_memdump_offline(void)
{
    for (sc_mode = 0; sc_mode <= 5; sc_mode++)
        run_diff("memdump/classification", sc_mem_dump_obj_case);
    for (sc_mode = 0; sc_mode <= 2; sc_mode++)
        run_diff("offline/lock-pairs", sc_offline_case);
}

static void run_mmap_actions(void)
{
    run_diff("compat/set-desc", sc_compat_set_desc_case);

    sc_long = 0;
    for (sc_mode = 0; sc_mode <= 6; sc_mode++)
        run_diff("action/prepare-type", sc_mmap_action_prepare_case);
    for (sc_mode = 7; sc_mode <= 11; sc_mode++)
        run_diff("action/prepare-error-override", sc_mmap_action_prepare_case);
    sc_mode = 1; sc_long = 1; run_diff("action/prepare-remap-error", sc_mmap_action_prepare_case);
    sc_mode = 3; sc_long = 2; run_diff("action/prepare-simple-error", sc_mmap_action_prepare_case);
    sc_mode = 4; sc_long = 3; run_diff("action/prepare-kernel-pages-error", sc_mmap_action_prepare_case);
    sc_long = 0;

    for (sc_mode = 0; sc_mode <= 5; sc_mode++) {
        sc_bool = (sc_mode & 1) != 0;
        sc_int_a = (sc_mode == 2);
        sc_long = 0;
        run_diff("action/complete-type-success", sc_mmap_action_complete_case);
    }
    sc_mode = 12; sc_bool = false; sc_int_a = 0; sc_long = 0; run_diff("action/complete-hide-remap", sc_mmap_action_complete_case);
    sc_mode = 13; sc_bool = true; run_diff("action/complete-hide-compat", sc_mmap_action_complete_case);
    sc_mode = 14; sc_bool = false; run_diff("action/complete-hide-io-error", sc_mmap_action_complete_case);
    sc_mode = 17; sc_bool = false; run_diff("action/complete-hide-invalid-type", sc_mmap_action_complete_case);
    sc_mode = 18; sc_bool = false; sc_long = 3; run_diff("action/complete-error-override", sc_mmap_action_complete_case);
    sc_mode = 18; sc_bool = true; run_diff("action/complete-error-override-compat", sc_mmap_action_complete_case);
    sc_mode = 1; sc_bool = false; sc_long = 1; run_diff("action/complete-mapped-error", sc_mmap_action_complete_case);
    sc_mode = 1; sc_bool = true; run_diff("action/complete-mapped-error-compat", sc_mmap_action_complete_case);
    sc_mode = 1; sc_bool = false; sc_long = 2; run_diff("action/complete-no-mapped-hook", sc_mmap_action_complete_case);
    sc_mode = 1; sc_bool = false; sc_long = 3; run_diff("action/complete-remap-error", sc_mmap_action_complete_case);
    sc_mode = 4; sc_bool = false; sc_long = 4; run_diff("action/complete-kernel-pages-error", sc_mmap_action_complete_case);
    sc_mode = 2; sc_bool = false; sc_long = 0; sc_int_a = 1; run_diff("action/complete-private-mutated", sc_mmap_action_complete_case);
    sc_long = 0; sc_int_a = 0; sc_bool = false;

    for (sc_mode = 0; sc_mode <= 7; sc_mode++) {
        sc_bool = false;
        sc_long = 0;
        run_diff("compat/vma-mmap-hook", sc_compat_vma_case);
    }
    sc_mode = 1; sc_long = -EINVAL_C; run_diff("compat/vma-hook-error", sc_compat_vma_case);
    sc_mode = 1; sc_long = 0; sc_bool = true; run_diff("compat/vma-direct-nothing", sc_compat_vma_case);
    sc_bool = false;
    sc_mode = 1; sc_long = 2; run_diff("compat/vma-remap-complete-error", sc_compat_vma_case);
    sc_mode = 1; sc_long = 3; run_diff("compat/vma-mapped-error", sc_compat_vma_case);
    sc_long = 0;
}

int main(void)
{
    setvbuf(stdout, NULL, _IONBF, 0);
    set_string_common();
    run_strings();
    set_string_common();
    run_vma_mm();
    set_string_common();
    run_vmalloc_arrays();
    set_string_common();
    run_folio_cases();
    set_string_common();
    run_overcommit_cmdline();
    set_string_common();
    run_memdump_offline();
    set_string_common();
    run_mmap_actions();

    printf("mm/util allocation/vma/folio/overcommit/mmap-action differential: comparisons=%llu failures=%llu\n",
           (unsigned long long)diff_checks, (unsigned long long)failures);
    return failures ? 1 : 0;
}
