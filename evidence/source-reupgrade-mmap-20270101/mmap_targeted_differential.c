// SPDX-License-Identifier: GPL-2.0-only
/*
 * Host-only targeted differential harness for mm/mmap.c.
 *
 * The oracle and Rust relocatable objects are linked into this executable.
 * Oracle-owned global symbols are renamed in host-only object copies; selected
 * translation-unit-local helpers are exposed under oracle_unit_/rust_unit_
 * aliases.  The machine instructions under test are the production object
 * instructions.  The stubs below are a controlled execution environment: they
 * close the objects' relocations, normalize pointers, record cross-object
 * calls, and provide deterministic answers for dependencies outside mm/mmap.c.
 *
 * This harness does not model the kernel scheduler or real maple-tree nodes.
 * It is a targeted semantic differential for validation/policy composition,
 * lock/seqcount call ordering, controlled VMA lookup boundary use, syscall
 * wrappers, and mmap flag construction.  Runtime mmap population/teardown is
 * covered separately by QEMU stress evidence.
 */

#define _GNU_SOURCE
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <sys/syscall.h>

/* -------------------------------------------------------------------------
 * Constants for the exact x86-64 migration configuration.
 * ------------------------------------------------------------------------- */

#define PAGE_SIZE64 0x1000ULL
#define PAGE_MASK64 0xfffffffffffff000ULL
#define PAGE_ALIGN_MASK64 0xfffULL
#define TASK_SIZE_64 0x00007ffffffff000ULL
#define TASK_SIZE32_NO3GB 0xffffe000ULL
#define TASK_SIZE32_3GB 0xc0000000ULL

#define EPERM 1
#define EINTR 4
#define EBADF 9
#define EAGAIN 11
#define ENOMEM 12
#define EACCES 13
#define EEXIST 17
#define ENODEV 19
#define EINVAL 22
#define EOVERFLOW 75
#define EOPNOTSUPP 95
#define EFAULT 14

#define PROT_READ 1ULL
#define PROT_WRITE 2ULL
#define PROT_EXEC 4ULL

#define MAP_SHARED 0x01ULL
#define MAP_PRIVATE 0x02ULL
#define MAP_SHARED_VALIDATE 0x03ULL
#define MAP_DROPPABLE 0x08ULL
#define MAP_TYPE 0x0fULL
#define MAP_FIXED 0x10ULL
#define MAP_ANONYMOUS 0x20ULL
#define MAP_GROWSDOWN 0x0100ULL
#define MAP_DENYWRITE 0x0800ULL
#define MAP_EXECUTABLE 0x1000ULL
#define MAP_LOCKED 0x2000ULL
#define MAP_NORESERVE 0x4000ULL
#define MAP_POPULATE 0x8000ULL
#define MAP_NONBLOCK 0x10000ULL
#define MAP_STACK 0x20000ULL
#define MAP_HUGETLB 0x40000ULL
#define MAP_SYNC 0x80000ULL
#define MAP_FIXED_NOREPLACE 0x100000ULL

#define VM_READ (1ULL << 0)
#define VM_WRITE (1ULL << 1)
#define VM_EXEC (1ULL << 2)
#define VM_SHARED (1ULL << 3)
#define VM_MAYREAD (1ULL << 4)
#define VM_MAYWRITE (1ULL << 5)
#define VM_MAYEXEC (1ULL << 6)
#define VM_MAYSHARE (1ULL << 7)
#define VM_GROWSDOWN (1ULL << 8)
#define VM_LOCKED (1ULL << 13)
#define VM_SEQ_READ (1ULL << 15)
#define VM_RAND_READ (1ULL << 16)
#define VM_DONTCOPY (1ULL << 17)
#define VM_ACCOUNT (1ULL << 20)
#define VM_NORESERVE (1ULL << 21)
#define VM_SYNC (1ULL << 23)
#define VM_WIPEONFORK (1ULL << 25)
#define VM_DONTDUMP (1ULL << 26)
#define VM_DROPPABLE (1ULL << 40)

#define FMODE_READ 0x1U
#define FMODE_WRITE 0x2U
#define FOP_MMAP_SYNC (1U << 2)
#define S_APPEND (1U << 2)
#define S_IFMT 0xf000U
#define S_IFREG 0x8000U
#define S_IFBLK 0x6000U
#define S_IFSOCK 0xc000U

#define READ_IMPLIES_EXEC (1U << 30)
#define ADDR_LIMIT_3GB (1U << 27)
#define TIF_ADDR32_BIT 27
#define MMF_TOPDOWN_BIT 31

#define MT_FLAGS_USE_RCU 0x2U
#define MT_FLAGS_LOCK_MASK 0x300U
#define MT_FLAGS_LOCK_EXTERN 0x300U

#define VM_UNMAPPED_AREA_TOPDOWN 1ULL

#define RLIMIT_DATA 1U
#define RLIMIT_AS 9U
#define RLIM_INFINITY UINT64_MAX

/* Layout offsets audited from the generated bindings and the oracle/candidate
 * machine code.  They are host fixture layout constants, not production ABI
 * substitutions. */
#define OFF_VMA_START 0x00UL
#define OFF_VMA_END 0x08UL
#define OFF_VMA_MM 0x10UL
#define OFF_VMA_PAGE_PROT 0x18UL
#define OFF_VMA_FLAGS 0x20UL
#define OFF_VMA_LOCK_SEQ 0x28UL
#define OFF_VMA_OPS 0x48UL
#define OFF_VMA_FILE 0x58UL
#define OFF_VMA_PRIVATE 0x60UL
#define OFF_VMA_REFCNT 0x80UL

#define OFF_MM_MT 0x40UL
#define OFF_MM_MMAP_BASE 0x50UL
#define OFF_MM_MAP_COUNT 0x88UL
#define OFF_MM_MMAP_LOCK 0x90UL
#define OFF_MM_LOCK_SEQ 0xc8UL
#define OFF_MM_TOTAL_VM 0xe0UL
#define OFF_MM_LOCKED_VM 0xe8UL
#define OFF_MM_DATA_VM 0xf8UL
#define OFF_MM_EXEC_VM 0x100UL
#define OFF_MM_STACK_VM 0x108UL
#define OFF_MM_DEF_FLAGS 0x110UL
#define OFF_MM_START_DATA 0x130UL
#define OFF_MM_END_DATA 0x138UL
#define OFF_MM_START_BRK 0x140UL
#define OFF_MM_BRK 0x148UL
#define OFF_MM_FLAGS 0x428UL

#define OFF_TASK_TI_FLAGS 0x00UL
#define OFF_TASK_MM 0x3c8UL
#define OFF_TASK_PID 0x448UL
#define OFF_TASK_PERSONALITY 0x3f8UL
#define OFF_TASK_SIGNAL 0x5d0UL
#define OFF_TASK_COMM 0x598UL
#define OFF_SIGNAL_RLIM_BASE 0x198UL
#define RLIM_ENTRY_SIZE 0x10UL

#define OFF_FILE_F_MODE 0x04UL
#define OFF_FILE_F_OP 0x08UL
#define OFF_FILE_F_MAPPING 0x10UL
#define OFF_FILE_F_INODE 0x20UL
#define OFF_FILE_F_PATH 0x40UL

#define OFF_FOP_FLAGS 0x08UL
#define OFF_FOP_MMAP 0x60UL
#define OFF_FOP_GET_UNMAPPED 0x98UL
#define OFF_FOP_MMAP_PREPARE 0x108UL

#define OFF_INODE_I_MODE 0x00UL
#define OFF_INODE_I_FLAGS 0x04UL

#define OFF_MT_FLAGS 0x04UL

/* ma_state/vma_iterator offsets used only by dependency stubs to observe the
 * iterator initialized by production code. */
#define OFF_MAS_TREE 0x00UL
#define OFF_MAS_INDEX 0x08UL
#define OFF_MAS_LAST 0x10UL
#define OFF_MAS_STATUS 0x48UL

#define STORE_SIZE 0x100UL
#define VMA_COUNT 16U
#define FILE_COUNT 2U
#define MM_SIZE 0x500UL
#define TASK_SIZE_STORE 0x800UL
#define SIGNAL_SIZE 0x300UL
#define FOP_SIZE 0x120UL
#define INODE_SIZE 0x80UL

static unsigned char vmas[VMA_COUNT][STORE_SIZE] __attribute__((aligned(64)));
static unsigned char files[FILE_COUNT][STORE_SIZE] __attribute__((aligned(64)));
static unsigned char fops[FILE_COUNT][FOP_SIZE] __attribute__((aligned(64)));
static unsigned char inodes[FILE_COUNT][INODE_SIZE] __attribute__((aligned(64)));
static unsigned char mappings[FILE_COUNT][STORE_SIZE] __attribute__((aligned(64)));
static unsigned char mm_store[MM_SIZE] __attribute__((aligned(64)));
static unsigned char oldmm_store[MM_SIZE] __attribute__((aligned(64)));
static unsigned char task_store[TASK_SIZE_STORE] __attribute__((aligned(64)));
static unsigned char signal_store[SIGNAL_SIZE] __attribute__((aligned(64)));
static unsigned char uf_store[0x40] __attribute__((aligned(64)));
static unsigned char mt_store[0x40] __attribute__((aligned(64)));

static inline uint64_t rd64(const void *base, unsigned long off)
{
    uint64_t v;
    memcpy(&v, (const unsigned char *)base + off, sizeof(v));
    return v;
}

static inline uint32_t rd32(const void *base, unsigned long off)
{
    uint32_t v;
    memcpy(&v, (const unsigned char *)base + off, sizeof(v));
    return v;
}

static inline uint16_t rd16(const void *base, unsigned long off)
{
    uint16_t v;
    memcpy(&v, (const unsigned char *)base + off, sizeof(v));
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

static inline void wr16(void *base, unsigned long off, uint16_t v)
{
    memcpy((unsigned char *)base + off, &v, sizeof(v));
}

static uint64_t hash_bytes(const void *data, size_t len)
{
    const unsigned char *p = data;
    uint64_t h = 1469598103934665603ULL;
    size_t i;
    for (i = 0; i < len; i++) {
        h ^= p[i];
        h *= 1099511628211ULL;
    }
    return h;
}

static uint64_t hash_cstr(const char *s)
{
    if (!s)
        return 0;
    return hash_bytes(s, strlen(s) + 1);
}

/* -------------------------------------------------------------------------
 * Stable labels and semantic event transcript.
 * ------------------------------------------------------------------------- */

static int range_id(const void *ptr, unsigned char *base, size_t stride,
                    unsigned int count, unsigned int first_label)
{
    uintptr_t p = (uintptr_t)ptr;
    unsigned int i;
    if (!p)
        return 0;
    for (i = 0; i < count; i++) {
        uintptr_t lo = (uintptr_t)(base + i * stride);
        uintptr_t hi = lo + stride;
        if (p >= lo && p < hi)
            return (int)(first_label + i);
    }
    return -1;
}

/* The special vmops objects are exposed in host copies; declare them early so
 * stubs can normalize the per-object function-table pointer to one label. */
extern unsigned char oracle_unit_special_mapping_vmops[];
extern unsigned char rust_unit_special_mapping_vmops[];

static int label_ptr(const void *ptr)
{
    int id;
    if (!ptr)
        return 0;
    id = range_id(ptr, &vmas[0][0], STORE_SIZE, VMA_COUNT, 1);
    if (id >= 0) return id;
    id = range_id(ptr, &files[0][0], STORE_SIZE, FILE_COUNT, 33);
    if (id >= 0) return id;
    id = range_id(ptr, &fops[0][0], FOP_SIZE, FILE_COUNT, 40);
    if (id >= 0) return id;
    id = range_id(ptr, &inodes[0][0], INODE_SIZE, FILE_COUNT, 45);
    if (id >= 0) return id;
    id = range_id(ptr, &mappings[0][0], STORE_SIZE, FILE_COUNT, 50);
    if (id >= 0) return id;
    if ((uintptr_t)ptr >= (uintptr_t)mm_store &&
        (uintptr_t)ptr < (uintptr_t)mm_store + sizeof(mm_store))
        return 60;
    if ((uintptr_t)ptr >= (uintptr_t)oldmm_store &&
        (uintptr_t)ptr < (uintptr_t)oldmm_store + sizeof(oldmm_store))
        return 61;
    if ((uintptr_t)ptr >= (uintptr_t)task_store &&
        (uintptr_t)ptr < (uintptr_t)task_store + sizeof(task_store))
        return 62;
    if ((uintptr_t)ptr >= (uintptr_t)signal_store &&
        (uintptr_t)ptr < (uintptr_t)signal_store + sizeof(signal_store))
        return 63;
    if ((uintptr_t)ptr >= (uintptr_t)uf_store &&
        (uintptr_t)ptr < (uintptr_t)uf_store + sizeof(uf_store))
        return 64;
    if ((uintptr_t)ptr >= (uintptr_t)mt_store &&
        (uintptr_t)ptr < (uintptr_t)mt_store + sizeof(mt_store))
        return 65;
    if (ptr == (void *)oracle_unit_special_mapping_vmops ||
        ptr == (void *)rust_unit_special_mapping_vmops)
        return 99;
    return -1;
}

#define EVENT_CAP 8192U
#define REPORT_CAP (384U * 1024U)

struct event {
    unsigned int code;
    int64_t v[8];
};

enum {
    EV_DOWN_READ = 1,
    EV_DOWN_READ_KILLABLE,
    EV_UP_READ,
    EV_DOWN_WRITE,
    EV_DOWN_WRITE_KILLABLE,
    EV_UP_WRITE,
    EV_DOWNGRADE_WRITE,
    EV_RAW_SPIN_LOCK,
    EV_RAW_SPIN_UNLOCK,
    EV_RESET_VMA_SEQCOUNTS,
    EV_UNMAPPED_AREA,
    EV_UNMAPPED_AREA_TOPDOWN,
    EV_ARCH_GUA,
    EV_ARCH_GUA_TOPDOWN,
    EV_SHMEM_GUA,
    EV_CUSTOM_GUA,
    EV_CAP_MMAP_ADDR,
    EV_PATH_NOEXEC,
    EV_CAN_DO_MLOCK,
    EV_EXECUTE_ONLY_PKEY,
    EV_MMAP_REGION,
    EV_MT_FIND,
    EV_MTREE_LOAD,
    EV_MAS_WALK,
    EV_MAS_PREV,
    EV_MAS_FIND,
    EV_EXPAND_DOWNWARDS,
    EV_POPULATE_VMA_PAGE_RANGE,
    EV_MM_POPULATE,
    EV_DO_BRK_FLAGS,
    EV_DO_VMI_MUNMAP,
    EV_DO_VMI_ALIGN_MUNMAP,
    EV_VM_MUNMAP_IMPL,
    EV_VM_MMAP_PGOFF,
    EV_FGET,
    EV_FPUT,
    EV_PRINTK,
    EV_PERCPU_ADD_BATCH,
    EV_GET_PAGE_PROT,
    EV_WANTS_WRITENOTIFY,
    EV_INSTALL_SPECIAL,
    EV_REMOVE_VMA,
    EV_TLB_GATHER_FULLMM,
    EV_UNMAP_VMAS,
    EV_FREE_PGTABLES,
    EV_TLB_FINISH,
    EV_MT_DESTROY,
    EV_MT_DUP,
    EV_MAS_STORE,
    EV_MAS_STORE_GFP,
    EV_MAS_DESTROY,
    EV_COPY_PAGE_RANGE,
    EV_ANON_VMA_FORK,
    EV_DUP_MM_EXE_FILE,
    EV_FLUSH_TLB_RANGE,
    EV_VM_AREA_DUP,
    EV_VM_AREA_FREE,
    EV_REFcount_WARN,
    EV_VMA_START_WRITE,
    EV_VMA_EXCLUDE_READERS,
    EV_SIMPLE_STRTOUL,
    EV_PERCPU_INIT_MANY,
    EV_VMA_STATE_INIT,
    EV_MAP_RMAP_INSERT_AFTER,
    EV_CAP_VM_ENOUGH,
    EV_VM_ENOUGH_MEMORY,
};

static struct event events[EVENT_CAP];
static size_t event_count;
static char report[REPORT_CAP];
static size_t report_len;
static unsigned int checks;
static unsigned int failures;
static FILE *oracle_trace_file;
static FILE *rust_trace_file;

static void record_event(unsigned int code, int64_t a0, int64_t a1, int64_t a2,
                         int64_t a3, int64_t a4, int64_t a5, int64_t a6, int64_t a7)
{
    if (event_count < EVENT_CAP) {
        events[event_count].code = code;
        events[event_count].v[0] = a0;
        events[event_count].v[1] = a1;
        events[event_count].v[2] = a2;
        events[event_count].v[3] = a3;
        events[event_count].v[4] = a4;
        events[event_count].v[5] = a5;
        events[event_count].v[6] = a6;
        events[event_count].v[7] = a7;
    }
    event_count++;
}

#define REC0(c) record_event((c),0,0,0,0,0,0,0,0)
#define REC1(c,a) record_event((c),(int64_t)(a),0,0,0,0,0,0,0)
#define REC2(c,a,b) record_event((c),(int64_t)(a),(int64_t)(b),0,0,0,0,0,0)
#define REC3(c,a,b,d) record_event((c),(int64_t)(a),(int64_t)(b),(int64_t)(d),0,0,0,0,0)
#define REC4(c,a,b,d,e) record_event((c),(int64_t)(a),(int64_t)(b),(int64_t)(d),(int64_t)(e),0,0,0,0)
#define REC5(c,a,b,d,e,f) record_event((c),(int64_t)(a),(int64_t)(b),(int64_t)(d),(int64_t)(e),(int64_t)(f),0,0,0)
#define REC6(c,a,b,d,e,f,g) record_event((c),(int64_t)(a),(int64_t)(b),(int64_t)(d),(int64_t)(e),(int64_t)(f),(int64_t)(g),0,0)
#define REC7(c,a,b,d,e,f,g,h) record_event((c),(int64_t)(a),(int64_t)(b),(int64_t)(d),(int64_t)(e),(int64_t)(f),(int64_t)(g),(int64_t)(h),0)
#define REC8(c,a,b,d,e,f,g,h,i) record_event((c),(int64_t)(a),(int64_t)(b),(int64_t)(d),(int64_t)(e),(int64_t)(f),(int64_t)(g),(int64_t)(h),(int64_t)(i))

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
    case EV_DOWN_READ: return "down_read";
    case EV_DOWN_READ_KILLABLE: return "down_read_killable";
    case EV_UP_READ: return "up_read";
    case EV_DOWN_WRITE: return "down_write";
    case EV_DOWN_WRITE_KILLABLE: return "down_write_killable";
    case EV_UP_WRITE: return "up_write";
    case EV_DOWNGRADE_WRITE: return "downgrade_write";
    case EV_RAW_SPIN_LOCK: return "raw_spin_lock";
    case EV_RAW_SPIN_UNLOCK: return "raw_spin_unlock";
    case EV_RESET_VMA_SEQCOUNTS: return "reset_vma_seqcounts";
    case EV_UNMAPPED_AREA: return "unmapped_area";
    case EV_UNMAPPED_AREA_TOPDOWN: return "unmapped_area_topdown";
    case EV_ARCH_GUA: return "arch_get_unmapped_area";
    case EV_ARCH_GUA_TOPDOWN: return "arch_get_unmapped_area_topdown";
    case EV_SHMEM_GUA: return "shmem_get_unmapped_area";
    case EV_CUSTOM_GUA: return "file_get_unmapped_area";
    case EV_CAP_MMAP_ADDR: return "cap_mmap_addr";
    case EV_PATH_NOEXEC: return "path_noexec";
    case EV_CAN_DO_MLOCK: return "can_do_mlock";
    case EV_EXECUTE_ONLY_PKEY: return "execute_only_pkey";
    case EV_MMAP_REGION: return "mmap_region";
    case EV_MT_FIND: return "mt_find";
    case EV_MTREE_LOAD: return "mtree_load";
    case EV_MAS_WALK: return "mas_walk";
    case EV_MAS_PREV: return "mas_prev";
    case EV_MAS_FIND: return "mas_find";
    case EV_EXPAND_DOWNWARDS: return "expand_downwards";
    case EV_POPULATE_VMA_PAGE_RANGE: return "populate_vma_page_range";
    case EV_MM_POPULATE: return "__mm_populate";
    case EV_DO_BRK_FLAGS: return "do_brk_flags";
    case EV_DO_VMI_MUNMAP: return "do_vmi_munmap";
    case EV_DO_VMI_ALIGN_MUNMAP: return "do_vmi_align_munmap";
    case EV_VM_MUNMAP_IMPL: return "__vm_munmap";
    case EV_VM_MMAP_PGOFF: return "vm_mmap_pgoff";
    case EV_FGET: return "fget";
    case EV_FPUT: return "fput";
    case EV_PRINTK: return "printk";
    case EV_PERCPU_ADD_BATCH: return "percpu_counter_add_batch";
    case EV_GET_PAGE_PROT: return "vm_get_page_prot";
    case EV_WANTS_WRITENOTIFY: return "vma_wants_writenotify";
    case EV_INSTALL_SPECIAL: return "__install_special_mapping";
    case EV_REMOVE_VMA: return "remove_vma";
    case EV_TLB_GATHER_FULLMM: return "tlb_gather_mmu_fullmm";
    case EV_UNMAP_VMAS: return "unmap_vmas";
    case EV_FREE_PGTABLES: return "free_pgtables";
    case EV_TLB_FINISH: return "tlb_finish_mmu";
    case EV_MT_DESTROY: return "__mt_destroy";
    case EV_MT_DUP: return "__mt_dup";
    case EV_MAS_STORE: return "mas_store";
    case EV_MAS_STORE_GFP: return "mas_store_gfp";
    case EV_MAS_DESTROY: return "mas_destroy";
    case EV_COPY_PAGE_RANGE: return "copy_page_range";
    case EV_ANON_VMA_FORK: return "anon_vma_fork";
    case EV_DUP_MM_EXE_FILE: return "dup_mm_exe_file";
    case EV_FLUSH_TLB_RANGE: return "flush_tlb_mm_range";
    case EV_VM_AREA_DUP: return "vm_area_dup";
    case EV_VM_AREA_FREE: return "vm_area_free";
    case EV_REFcount_WARN: return "refcount_warn_saturate";
    case EV_VMA_START_WRITE: return "__vma_start_write";
    case EV_VMA_EXCLUDE_READERS: return "__vma_exclude_readers_for_detach";
    case EV_SIMPLE_STRTOUL: return "simple_strtoul";
    case EV_PERCPU_INIT_MANY: return "__percpu_counter_init_many";
    case EV_VMA_STATE_INIT: return "vma_state_init";
    case EV_MAP_RMAP_INSERT_AFTER: return "mapping_rmap_tree_insert_after";
    case EV_CAP_VM_ENOUGH: return "cap_vm_enough_memory";
    case EV_VM_ENOUGH_MEMORY: return "__vm_enough_memory";
    default: return "unknown";
    }
}

static void append_events_to_report(void)
{
    size_t i, j;
    reportf("events count=%zu\n", event_count);
    for (i = 0; i < event_count && i < EVENT_CAP; i++) {
        reportf("event[%zu]=%s", i, event_name(events[i].code));
        for (j = 0; j < 8; j++)
            reportf("%c%llx", j == 0 ? '(' : ',', (unsigned long long)events[i].v[j]);
        reportf(")\n");
    }
}

/* -------------------------------------------------------------------------
 * Controlled dependency state.
 * ------------------------------------------------------------------------- */

static uint64_t arch_gua_result;
static uint64_t arch_gua_topdown_result;
static uint64_t shmem_gua_result;
static uint64_t custom_gua_result;
static uint64_t unmapped_area_result;
static uint64_t unmapped_area_topdown_result;
static int cap_mmap_addr_result;
static int path_noexec_result;
static bool can_do_mlock_result;
static int execute_only_pkey_result;
static bool mmap_region_use_result;
static uint64_t mmap_region_result;
static int down_write_killable_result;
static int down_read_killable_result;
static int expand_downwards_result;
static int do_brk_flags_result;
static int do_vmi_munmap_result;
static int do_vmi_align_munmap_result;
static int vm_munmap_impl_result;
static uint64_t vm_mmap_pgoff_result;
static void *fget_result;
static uint64_t vm_get_page_prot_result;
static bool vma_wants_writenotify_result;
static void *install_special_result;
static int cap_vm_enough_memory_result;
static int vm_enough_memory_result;
static int anon_vma_fork_result;
static int copy_page_range_result;
static int mt_dup_result;
static int mas_store_result;
static int mas_store_gfp_result;
static long populate_vma_page_range_result;
static long mm_populate_result;

/* Controlled linear VMA model.  Entries are sorted by construction in reset/
 * scenario helpers.  This is not a maple-tree implementation; it supplies
 * deterministic boundary answers to the object-under-test's tree dependency. */
struct tree_entry {
    unsigned int slot;
    uint64_t start;
    uint64_t end;
};
static struct tree_entry tree_entries[8];
static unsigned int tree_count;

struct mas_shadow {
    void *mas;
    uint64_t base;
    bool valid;
    bool prev_called;
    int prev_index;
};
static struct mas_shadow shadows[16];

static void tree_clear(void)
{
    tree_count = 0;
    memset(tree_entries, 0, sizeof(tree_entries));
    memset(shadows, 0, sizeof(shadows));
}

static void tree_add(unsigned int slot, uint64_t start, uint64_t end, uint64_t flags)
{
    unsigned int i, pos;
    if (tree_count >= 8)
        abort();
    pos = tree_count;
    for (i = 0; i < tree_count; i++) {
        if (start < tree_entries[i].start) {
            pos = i;
            break;
        }
    }
    for (i = tree_count; i > pos; i--)
        tree_entries[i] = tree_entries[i - 1];
    tree_entries[pos].slot = slot;
    tree_entries[pos].start = start;
    tree_entries[pos].end = end;
    tree_count++;
    memset(vmas[slot], 0, STORE_SIZE);
    wr64(vmas[slot], OFF_VMA_START, start);
    wr64(vmas[slot], OFF_VMA_END, end);
    wr64(vmas[slot], OFF_VMA_MM, (uint64_t)(uintptr_t)mm_store);
    wr64(vmas[slot], OFF_VMA_FLAGS, flags);
    wr32(vmas[slot], OFF_VMA_REFCNT, 1);
}

static int tree_find_index_at_or_after(uint64_t index, uint64_t max, bool update_start,
                                       uint64_t *update, int *index_out)
{
    unsigned int i;
    for (i = 0; i < tree_count; i++) {
        uint64_t start = tree_entries[i].start;
        uint64_t end = tree_entries[i].end;
        if (end > index && start <= max) {
            if (update_start && update)
                *update = start;
            if (index_out)
                *index_out = (int)i;
            return (int)i;
        }
        if (start > max)
            break;
    }
    return -1;
}

static int tree_find_containing(uint64_t addr)
{
    unsigned int i;
    for (i = 0; i < tree_count; i++) {
        if (tree_entries[i].start <= addr && addr < tree_entries[i].end)
            return (int)i;
    }
    return -1;
}

static struct mas_shadow *shadow_for(void *mas, bool create)
{
    unsigned int i;
    for (i = 0; i < 16; i++) {
        if (shadows[i].valid && shadows[i].mas == mas)
            return &shadows[i];
    }
    if (!create)
        return NULL;
    for (i = 0; i < 16; i++) {
        if (!shadows[i].valid) {
            shadows[i].valid = true;
            shadows[i].mas = mas;
            shadows[i].base = 0;
            shadows[i].prev_called = false;
            shadows[i].prev_index = -2;
            return &shadows[i];
        }
    }
    return NULL;
}

/* -------------------------------------------------------------------------
 * Undefined-data definitions required by the complete objects.
 * ------------------------------------------------------------------------- */

uint64_t const_current_task;
uint64_t mmap_min_addr;
int sysctl_max_map_count;
int sysctl_overcommit_memory;
uint64_t sysctl_user_reserve_kbytes;
uint64_t sysctl_admin_reserve_kbytes;
unsigned char boot_cpu_data[0x100] __attribute__((aligned(64)));
uint64_t vm_committed_as[8] __attribute__((aligned(64)));
int vm_committed_as_batch;
uint64_t vm_zone_stat[16] __attribute__((aligned(64)));
unsigned char param_ops_bool[0x40] __attribute__((aligned(64)));

/* Object-owned mutable state.  The oracle host copy is renamed, while the
 * Rust copy retains the production global names. */
extern uint64_t stack_guard_gap;
extern uint64_t oracle_stack_guard_gap;
extern unsigned char oracle_unit_ignore_rlimit_data;
extern unsigned char rust_unit_ignore_rlimit_data;
extern unsigned char oracle_unit_may_expand_once;
extern unsigned char rust_unit_may_expand_once;
extern unsigned char oracle_unit_remap_once;
extern unsigned char rust_unit_remap_once;

/* GCC and rustc emit the two translation-unit-local __already_done bytes in
 * opposite compile-unit order.  The names above follow the object-local symbol
 * number, not the semantic user: oracle __already_done.1 is the may_expand
 * once byte and oracle __already_done.2 is remap_file_pages; rustc uses the
 * reverse order.  Both implementations have independent once bytes, so these
 * accessors normalize that representation difference for validation. */
static inline unsigned char *may_expand_once_var(bool oracle)
{
    return oracle ? &oracle_unit_remap_once : &rust_unit_may_expand_once;
}

static inline unsigned char *remap_file_pages_once_var(bool oracle)
{
    return oracle ? &oracle_unit_may_expand_once : &rust_unit_remap_once;
}

/* -------------------------------------------------------------------------
 * Dependency stubs.  Only the exercised ones have semantic behavior; generic
 * zero stubs close relocation paths not taken by this targeted harness.
 * ------------------------------------------------------------------------- */

void down_read(void *sem)
{
    REC1(EV_DOWN_READ, label_ptr(sem));
}

int down_read_killable(void *sem)
{
    REC1(EV_DOWN_READ_KILLABLE, label_ptr(sem));
    return down_read_killable_result;
}

void up_read(void *sem)
{
    REC1(EV_UP_READ, label_ptr(sem));
}

void down_write(void *sem)
{
    REC1(EV_DOWN_WRITE, label_ptr(sem));
}

int down_write_killable(void *sem)
{
    REC1(EV_DOWN_WRITE_KILLABLE, label_ptr(sem));
    return down_write_killable_result;
}

void up_write(void *sem)
{
    REC1(EV_UP_WRITE, label_ptr(sem));
}

void downgrade_write(void *sem)
{
    REC1(EV_DOWNGRADE_WRITE, label_ptr(sem));
}

void _raw_spin_lock(void *lock)
{
    REC1(EV_RAW_SPIN_LOCK, label_ptr(lock));
}

void _raw_spin_unlock(void *lock)
{
    REC1(EV_RAW_SPIN_UNLOCK, label_ptr(lock));
}

void __mm_reset_vma_seqcounts(void *mm)
{
    REC1(EV_RESET_VMA_SEQCOUNTS, label_ptr(mm));
}

uint64_t unmapped_area(void *info)
{
    REC7(EV_UNMAPPED_AREA,
         rd64(info, 0x00), rd64(info, 0x08), rd64(info, 0x10), rd64(info, 0x18),
         rd64(info, 0x20), rd64(info, 0x28), rd64(info, 0x30));
    return unmapped_area_result;
}

uint64_t unmapped_area_topdown(void *info)
{
    REC7(EV_UNMAPPED_AREA_TOPDOWN,
         rd64(info, 0x00), rd64(info, 0x08), rd64(info, 0x10), rd64(info, 0x18),
         rd64(info, 0x20), rd64(info, 0x28), rd64(info, 0x30));
    return unmapped_area_topdown_result;
}

uint64_t arch_get_unmapped_area(void *file, uint64_t addr, uint64_t len,
                                uint64_t pgoff, uint64_t flags, uint64_t vma_flags)
{
    uint64_t ret = (flags & MAP_FIXED) ? addr : arch_gua_result;
    REC6(EV_ARCH_GUA, label_ptr(file), addr, len, pgoff, flags, vma_flags);
    return ret;
}

uint64_t arch_get_unmapped_area_topdown(void *file, uint64_t addr, uint64_t len,
                                        uint64_t pgoff, uint64_t flags, uint64_t vma_flags)
{
    uint64_t ret = (flags & MAP_FIXED) ? addr : arch_gua_topdown_result;
    REC6(EV_ARCH_GUA_TOPDOWN, label_ptr(file), addr, len, pgoff, flags, vma_flags);
    return ret;
}

uint64_t shmem_get_unmapped_area(void *file, uint64_t addr, uint64_t len,
                                 uint64_t pgoff, uint64_t flags)
{
    uint64_t ret = (flags & MAP_FIXED) ? addr : shmem_gua_result;
    REC5(EV_SHMEM_GUA, label_ptr(file), addr, len, pgoff, flags);
    return ret;
}

static uint64_t custom_get_unmapped_area(void *file, uint64_t addr, uint64_t len,
                                         uint64_t pgoff, uint64_t flags)
{
    uint64_t ret = (flags & MAP_FIXED) ? addr : custom_gua_result;
    REC5(EV_CUSTOM_GUA, label_ptr(file), addr, len, pgoff, flags);
    return ret;
}

int cap_mmap_addr(uint64_t addr)
{
    REC1(EV_CAP_MMAP_ADDR, addr);
    return cap_mmap_addr_result;
}

int path_noexec(const void *path)
{
    REC1(EV_PATH_NOEXEC, label_ptr(path));
    return path_noexec_result;
}

bool can_do_mlock(void)
{
    REC0(EV_CAN_DO_MLOCK);
    return can_do_mlock_result;
}

int __execute_only_pkey(void *mm)
{
    REC1(EV_EXECUTE_ONLY_PKEY, label_ptr(mm));
    return execute_only_pkey_result;
}

uint64_t mmap_region(void *file, uint64_t addr, uint64_t len, uint64_t vma_flags,
                     uint64_t pgoff, void *uf)
{
    REC6(EV_MMAP_REGION, label_ptr(file), addr, len, vma_flags, pgoff, label_ptr(uf));
    return mmap_region_use_result ? mmap_region_result : addr;
}

void *mt_find(void *mt, uint64_t *index, uint64_t max)
{
    uint64_t in = *index;
    int idx = tree_find_index_at_or_after(in, max, true, index, NULL);
    void *ret = idx >= 0 ? vmas[tree_entries[idx].slot] : NULL;
    REC5(EV_MT_FIND, label_ptr(mt), in, max, idx, label_ptr(ret));
    return ret;
}

void *mtree_load(void *mt, uint64_t index)
{
    int idx = tree_find_containing(index);
    void *ret = idx >= 0 ? vmas[tree_entries[idx].slot] : NULL;
    REC4(EV_MTREE_LOAD, label_ptr(mt), index, idx, label_ptr(ret));
    return ret;
}

void *mas_walk(void *mas)
{
    uint64_t index = rd64(mas, OFF_MAS_INDEX);
    struct mas_shadow *sh = shadow_for(mas, true);
    int idx = tree_find_containing(index);
    void *ret = NULL;
    if (sh) {
        sh->base = index;
        sh->prev_called = false;
        sh->prev_index = -2;
    }
    if (idx >= 0) {
        ret = vmas[tree_entries[idx].slot];
        wr64(mas, OFF_MAS_INDEX, tree_entries[idx].start);
        wr64(mas, OFF_MAS_LAST, tree_entries[idx].end - 1);
    }
    REC5(EV_MAS_WALK, index, idx, label_ptr(ret), rd64(mas, OFF_MAS_INDEX), rd64(mas, OFF_MAS_LAST));
    return ret;
}

void *mas_prev(void *mas, uint64_t min)
{
    struct mas_shadow *sh = shadow_for(mas, true);
    uint64_t base = sh ? sh->base : rd64(mas, OFF_MAS_INDEX);
    int best = -1;
    unsigned int i;
    void *ret = NULL;
    for (i = 0; i < tree_count; i++) {
        if (tree_entries[i].end <= base && tree_entries[i].end > min)
            best = (int)i;
    }
    if (best >= 0) {
        ret = vmas[tree_entries[best].slot];
        wr64(mas, OFF_MAS_INDEX, tree_entries[best].start);
        wr64(mas, OFF_MAS_LAST, tree_entries[best].end - 1);
    }
    if (sh) {
        sh->prev_called = true;
        sh->prev_index = best;
    }
    REC6(EV_MAS_PREV, base, min, best, label_ptr(ret), rd64(mas, OFF_MAS_INDEX), rd64(mas, OFF_MAS_LAST));
    return ret;
}

void *mas_find(void *mas, uint64_t max)
{
    struct mas_shadow *sh = shadow_for(mas, true);
    uint64_t in_index = rd64(mas, OFF_MAS_INDEX);
    uint64_t in_last = rd64(mas, OFF_MAS_LAST);
    int idx = -1;
    void *ret = NULL;
    if (sh && sh->prev_called) {
        if (sh->prev_index >= 0) {
            unsigned int next = (unsigned int)sh->prev_index + 1;
            if (next < tree_count && tree_entries[next].start <= max)
                idx = (int)next;
        } else {
            idx = tree_find_index_at_or_after(sh->base, max, false, NULL, NULL);
            if (idx >= 0 && tree_entries[idx].end <= sh->base)
                idx = -1;
        }
    } else {
        uint64_t search = in_index;
        unsigned int scan;
        /* maple iteration is cursor-like: when the iterator already denotes
         * the current entry exactly, mas_find() advances beyond that entry.
         * A freshly initialized iterator has last=0 (or an address explicitly
         * set by vma_iter_set()), so this does not suppress the first lookup. */
        for (scan = 0; scan < tree_count; scan++) {
            if (tree_entries[scan].start == in_index &&
                tree_entries[scan].end != 0 &&
                tree_entries[scan].end - 1 == in_last) {
                search = in_last + 1;
                break;
            }
        }
        idx = tree_find_index_at_or_after(search, max, false, NULL, NULL);
    }
    if (idx >= 0) {
        ret = vmas[tree_entries[idx].slot];
        wr64(mas, OFF_MAS_INDEX, tree_entries[idx].start);
        wr64(mas, OFF_MAS_LAST, tree_entries[idx].end - 1);
    }
    REC8(EV_MAS_FIND, in_index, in_last, max, idx, label_ptr(ret),
         rd64(mas, OFF_MAS_INDEX), rd64(mas, OFF_MAS_LAST), sh && sh->prev_called);
    return ret;
}

int expand_downwards(void *vma, uint64_t address)
{
    REC2(EV_EXPAND_DOWNWARDS, label_ptr(vma), address);
    return expand_downwards_result;
}

long populate_vma_page_range(void *vma, uint64_t start, uint64_t end, int *locked)
{
    REC4(EV_POPULATE_VMA_PAGE_RANGE, label_ptr(vma), start, end, locked ? 1 : 0);
    return populate_vma_page_range_result;
}

int __mm_populate(uint64_t addr, uint64_t len, int ignore_errors)
{
    REC3(EV_MM_POPULATE, addr, len, ignore_errors);
    return (int)mm_populate_result;
}

int do_brk_flags(void *vmi, void *vma, uint64_t addr, uint64_t len, uint64_t vma_flags)
{
    REC6(EV_DO_BRK_FLAGS, label_ptr((void *)(uintptr_t)rd64(vmi, OFF_MAS_TREE)), label_ptr(vma), addr, len,
         vma_flags, rd64(vmi, OFF_MAS_INDEX));
    return do_brk_flags_result;
}

int do_vmi_munmap(void *vmi, void *mm, uint64_t start, uint64_t len, void *uf, bool unlock)
{
    REC8(EV_DO_VMI_MUNMAP, label_ptr((void *)(uintptr_t)rd64(vmi, OFF_MAS_TREE)), label_ptr(mm), start, len,
         label_ptr(uf), unlock, rd64(vmi, OFF_MAS_INDEX), rd64(vmi, OFF_MAS_LAST));
    return do_vmi_munmap_result;
}

int do_vmi_align_munmap(void *vmi, void *vma, void *mm, uint64_t start, uint64_t end,
                        void *uf, bool unlock)
{
    REC8(EV_DO_VMI_ALIGN_MUNMAP, label_ptr((void *)(uintptr_t)rd64(vmi, OFF_MAS_TREE)), label_ptr(vma), label_ptr(mm),
         start, end, label_ptr(uf), unlock, rd64(vmi, OFF_MAS_INDEX));
    return do_vmi_align_munmap_result;
}

int __vm_munmap(uint64_t start, uint64_t len, bool unlock)
{
    REC3(EV_VM_MUNMAP_IMPL, start, len, unlock);
    return vm_munmap_impl_result;
}

uint64_t vm_mmap_pgoff(void *file, uint64_t addr, uint64_t len, uint64_t prot,
                       uint64_t flags, uint64_t pgoff)
{
    REC6(EV_VM_MMAP_PGOFF, label_ptr(file), addr, len, prot, flags, pgoff);
    return vm_mmap_pgoff_result;
}

void *fget(unsigned int fd)
{
    REC1(EV_FGET, fd);
    return fget_result;
}

void fput(void *file)
{
    REC1(EV_FPUT, label_ptr(file));
}

int _printk(const char *fmt, ...)
{
    va_list ap;
    const char *a0;
    uint64_t a1, a2, a3;
    const char *a4;
    uint64_t fmt_hash = hash_cstr(fmt);

    va_start(ap, fmt);
    a0 = va_arg(ap, const char *);
    a1 = va_arg(ap, uint64_t);
    if (strstr(fmt, "VmData")) {
        a2 = va_arg(ap, uint64_t);
        a3 = va_arg(ap, uint64_t);
        a4 = va_arg(ap, const char *);
        REC6(EV_PRINTK, fmt_hash, hash_cstr(a0), a1, a2, a3, hash_cstr(a4));
    } else {
        REC3(EV_PRINTK, fmt_hash, hash_cstr(a0), a1);
    }
    va_end(ap);
    return 0;
}

void percpu_counter_add_batch(void *counter, int64_t amount, int32_t batch)
{
    REC3(EV_PERCPU_ADD_BATCH, counter == (void *)vm_committed_as, amount, batch);
}

uint64_t vm_get_page_prot(uint64_t flags)
{
    REC1(EV_GET_PAGE_PROT, flags);
    return vm_get_page_prot_result;
}

bool vma_wants_writenotify(void *vma, uint64_t pgprot)
{
    REC2(EV_WANTS_WRITENOTIFY, label_ptr(vma), pgprot);
    return vma_wants_writenotify_result;
}

void *__install_special_mapping(void *mm, uint64_t addr, uint64_t len, uint64_t flags,
                                void *priv, const void *ops)
{
    REC6(EV_INSTALL_SPECIAL, label_ptr(mm), addr, len, flags, label_ptr(priv), label_ptr(ops));
    return install_special_result;
}

void remove_vma(void *vma)
{
    REC1(EV_REMOVE_VMA, label_ptr(vma));
}

void tlb_gather_mmu_fullmm(void *tlb, void *mm)
{
    REC2(EV_TLB_GATHER_FULLMM, tlb != NULL, label_ptr(mm));
}

void unmap_vmas(void *tlb, void *desc)
{
    REC2(EV_UNMAP_VMAS, tlb != NULL, desc != NULL);
}

void free_pgtables(void *tlb, void *desc)
{
    REC2(EV_FREE_PGTABLES, tlb != NULL, desc != NULL);
}

void tlb_finish_mmu(void *tlb)
{
    REC1(EV_TLB_FINISH, tlb != NULL);
}

void __mt_destroy(void *mt)
{
    REC1(EV_MT_DESTROY, label_ptr(mt));
}

int __mt_dup(void *oldmt, void *newmt, unsigned int gfp)
{
    REC3(EV_MT_DUP, label_ptr(oldmt), label_ptr(newmt), gfp);
    return mt_dup_result;
}

int mas_store(void *mas, void *entry)
{
    REC4(EV_MAS_STORE, rd64(mas, OFF_MAS_INDEX), rd64(mas, OFF_MAS_LAST), label_ptr(entry), rd32(mas, OFF_MAS_STATUS));
    return mas_store_result;
}

int mas_store_gfp(void *mas, void *entry, unsigned int gfp)
{
    REC5(EV_MAS_STORE_GFP, rd64(mas, OFF_MAS_INDEX), rd64(mas, OFF_MAS_LAST), label_ptr(entry), gfp,
         rd32(mas, OFF_MAS_STATUS));
    return mas_store_gfp_result;
}

void mas_destroy(void *mas)
{
    REC2(EV_MAS_DESTROY, rd64(mas, OFF_MAS_INDEX), rd64(mas, OFF_MAS_LAST));
}

int copy_page_range(void *dst, void *src)
{
    REC2(EV_COPY_PAGE_RANGE, label_ptr(dst), label_ptr(src));
    return copy_page_range_result;
}

int anon_vma_fork(void *dst, void *src)
{
    REC2(EV_ANON_VMA_FORK, label_ptr(dst), label_ptr(src));
    return anon_vma_fork_result;
}

void dup_mm_exe_file(void *mm, void *oldmm)
{
    REC2(EV_DUP_MM_EXE_FILE, label_ptr(mm), label_ptr(oldmm));
}

void flush_tlb_mm_range(void *mm, uint64_t start, uint64_t end, unsigned int stride_shift,
                        bool freed_tables)
{
    REC5(EV_FLUSH_TLB_RANGE, label_ptr(mm), start, end, stride_shift, freed_tables);
}

void *vm_area_dup(void *vma)
{
    REC1(EV_VM_AREA_DUP, label_ptr(vma));
    return vma;
}

void vm_area_free(void *vma)
{
    REC1(EV_VM_AREA_FREE, label_ptr(vma));
}

void refcount_warn_saturate(void *ref, int type)
{
    REC2(EV_REFcount_WARN, label_ptr(ref), type);
}

int __vma_start_write(void *vma, int type)
{
    REC2(EV_VMA_START_WRITE, label_ptr(vma), type);
    return 0;
}

void __vma_exclude_readers_for_detach(void *vma)
{
    REC1(EV_VMA_EXCLUDE_READERS, label_ptr(vma));
}

uint64_t simple_strtoul(const char *cp, char **endp, unsigned int base)
{
    uint64_t ret = 0;
    unsigned int digit;
    REC3(EV_SIMPLE_STRTOUL, hash_cstr(cp), base, endp != NULL);
    while (*cp) {
        if (*cp >= '0' && *cp <= '9')
            digit = (unsigned int)(*cp - '0');
        else
            break;
        if (digit >= base)
            break;
        ret = ret * base + digit;
        cp++;
    }
    if (endp)
        *endp = (char *)cp;
    return ret;
}

int __percpu_counter_init_many(void *fbc, int64_t amount, unsigned int gfp,
                               uint64_t nr, void *key)
{
    REC5(EV_PERCPU_INIT_MANY, fbc == (void *)vm_committed_as, amount, gfp, nr, key != NULL);
    return 0;
}

void vma_state_init(void)
{
    REC0(EV_VMA_STATE_INIT);
}

void mapping_rmap_tree_insert_after(void *vma, void *after, void *mapping)
{
    REC3(EV_MAP_RMAP_INSERT_AFTER, label_ptr(vma), label_ptr(after), label_ptr(mapping));
}

int cap_vm_enough_memory(void *mm, uint64_t pages)
{
    REC2(EV_CAP_VM_ENOUGH, label_ptr(mm), pages);
    return cap_vm_enough_memory_result;
}

int __vm_enough_memory(void *mm, uint64_t pages, int cap_sys_admin)
{
    REC3(EV_VM_ENOUGH_MEMORY, label_ptr(mm), pages, cap_sys_admin);
    return vm_enough_memory_result;
}

/* Unused-or-rare dependency zero stubs.  Their exact return type is irrelevant
 * at the ELF relocation level; the harness does not exercise these paths. */
long mmap_min_addr_unused_never(void) { return 0; }
long unmap_region(void) { return 0; }
long vma_state_never(void) { return 0; }
long tlb_gather_mmu(void) { return 0; }
long vm_area_alloc_never(void) { return 0; }

/* Some dependencies are simple enough that returning zero/NULL is the correct
 * controlled default even if an untested path reaches them. */
long mmap_region_never(void) { return 0; }
long expand_stack_locked_never(void) { return 0; }

/* -------------------------------------------------------------------------
 * Exposed symbols under test.
 * ------------------------------------------------------------------------- */

extern uint64_t oracle_do_mmap(void *file, uint64_t addr, uint64_t len, uint64_t prot,
                               uint64_t flags, uint64_t vma_flags, uint64_t pgoff,
                               uint64_t *populate, void *uf);
extern uint64_t do_mmap(void *file, uint64_t addr, uint64_t len, uint64_t prot,
                        uint64_t flags, uint64_t vma_flags, uint64_t pgoff,
                        uint64_t *populate, void *uf);
extern int oracle_do_munmap(void *mm, uint64_t start, uint64_t len, void *uf);
extern int do_munmap(void *mm, uint64_t start, uint64_t len, void *uf);
extern int oracle_vm_munmap(uint64_t start, uint64_t len);
extern int vm_munmap(uint64_t start, uint64_t len);
extern bool oracle_may_expand_vm(void *mm, const void *flags, uint64_t npages);
extern bool may_expand_vm(void *mm, const void *flags, uint64_t npages);
extern void oracle_vm_stat_account(void *mm, uint64_t flags, int64_t npages);
extern void vm_stat_account(void *mm, uint64_t flags, int64_t npages);
extern bool oracle_mlock_future_ok(const void *mm, bool locked, uint64_t bytes);
extern bool mlock_future_ok(const void *mm, bool locked, uint64_t bytes);
extern uint64_t oracle_vm_unmapped_area(void *info);
extern uint64_t vm_unmapped_area(void *info);
extern uint64_t oracle_mm_get_unmapped_area(void *file, uint64_t addr, uint64_t len,
                                             uint64_t pgoff, uint64_t flags);
extern uint64_t mm_get_unmapped_area(void *file, uint64_t addr, uint64_t len,
                                      uint64_t pgoff, uint64_t flags);
extern uint64_t oracle_mm_get_unmapped_area_vmaflags(void *file, uint64_t addr, uint64_t len,
                                                      uint64_t pgoff, uint64_t flags, uint64_t vmaflags);
extern uint64_t mm_get_unmapped_area_vmaflags(void *file, uint64_t addr, uint64_t len,
                                               uint64_t pgoff, uint64_t flags, uint64_t vmaflags);
extern uint64_t oracle___get_unmapped_area(void *file, uint64_t addr, uint64_t len,
                                            uint64_t pgoff, uint64_t flags, uint64_t vmaflags);
extern uint64_t __get_unmapped_area(void *file, uint64_t addr, uint64_t len,
                                     uint64_t pgoff, uint64_t flags, uint64_t vmaflags);
extern uint64_t oracle_generic_get_unmapped_area(void *file, uint64_t addr, uint64_t len,
                                                  uint64_t pgoff, uint64_t flags, uint64_t vmaflags);
extern uint64_t generic_get_unmapped_area(void *file, uint64_t addr, uint64_t len,
                                           uint64_t pgoff, uint64_t flags, uint64_t vmaflags);
extern uint64_t oracle_generic_get_unmapped_area_topdown(void *file, uint64_t addr, uint64_t len,
                                                          uint64_t pgoff, uint64_t flags, uint64_t vmaflags);
extern uint64_t generic_get_unmapped_area_topdown(void *file, uint64_t addr, uint64_t len,
                                                   uint64_t pgoff, uint64_t flags, uint64_t vmaflags);
extern void *oracle_find_vma(void *mm, uint64_t addr);
extern void *find_vma(void *mm, uint64_t addr);
extern void *oracle_find_vma_intersection(void *mm, uint64_t start, uint64_t end);
extern void *find_vma_intersection(void *mm, uint64_t start, uint64_t end);
extern void *oracle_find_vma_prev(void *mm, uint64_t addr, void **pprev);
extern void *find_vma_prev(void *mm, uint64_t addr, void **pprev);
extern int oracle_expand_stack_locked(void *vma, uint64_t addr);
extern int expand_stack_locked(void *vma, uint64_t addr);
extern void *oracle_find_extend_vma_locked(void *mm, uint64_t addr);
extern void *find_extend_vma_locked(void *mm, uint64_t addr);
extern bool oracle_mmap_read_lock_maybe_expand(void *mm, void *vma, uint64_t addr, bool write);
extern bool mmap_read_lock_maybe_expand(void *mm, void *vma, uint64_t addr, bool write);
extern void oracle_vma_set_page_prot(void *vma);
extern void vma_set_page_prot(void *vma);
extern bool oracle_vma_is_special_mapping(const void *vma, const void *sm);
extern bool vma_is_special_mapping(const void *vma, const void *sm);
extern void *oracle__install_special_mapping(void *mm, uint64_t addr, uint64_t len,
                                              uint64_t flags, const void *spec);
extern void *_install_special_mapping(void *mm, uint64_t addr, uint64_t len,
                                       uint64_t flags, const void *spec);
extern uint64_t oracle_ksys_mmap_pgoff(uint64_t addr, uint64_t len, uint64_t prot,
                                        uint64_t flags, uint64_t fd, uint64_t pgoff);
extern uint64_t ksys_mmap_pgoff(uint64_t addr, uint64_t len, uint64_t prot,
                                 uint64_t flags, uint64_t fd, uint64_t pgoff);
extern int oracle_vm_brk_flags(uint64_t addr, uint64_t request, bool is_exec);
extern int vm_brk_flags(uint64_t addr, uint64_t request, bool is_exec);
extern void oracle_exit_mmap(void *mm);
extern void exit_mmap(void *mm);
extern void oracle_mmap_init(void);
extern void mmap_init(void);
extern long oracle___x64_sys_munmap(void *regs);
extern long __x64_sys_munmap(void *regs);
extern long oracle___x64_sys_remap_file_pages(void *regs);
extern long __x64_sys_remap_file_pages(void *regs);

extern void oracle_unit_vma_end_write_all(void *mm);
extern void rust_unit_vma_end_write_all(void *mm);
extern void oracle_unit_mmap_write_lock(void *mm);
extern void rust_unit_mmap_write_lock(void *mm);
extern int oracle_unit_mmap_write_lock_killable(void *mm);
extern int rust_unit_mmap_write_lock_killable(void *mm);
extern void oracle_unit_mmap_write_unlock(void *mm);
extern void rust_unit_mmap_write_unlock(void *mm);
extern uint64_t oracle_unit_vm_start_gap(void *vma);
extern uint64_t rust_unit_vm_start_gap(void *vma);
extern void oracle_unit_mt_clear_in_rcu(void *mt);
extern void rust_unit_mt_clear_in_rcu(void *mt);
extern void oracle_unit_vm_unacct_memory(int64_t pages);
extern void rust_unit_vm_unacct_memory(int64_t pages);
extern uint64_t oracle_unit___do_sys_brk(uint64_t brk);
extern uint64_t rust_unit___do_sys_brk(uint64_t brk);

/* -------------------------------------------------------------------------
 * Fixture helpers.
 * ------------------------------------------------------------------------- */

static void set_rlimit(unsigned int resource, uint64_t cur, uint64_t max)
{
    wr64(signal_store, OFF_SIGNAL_RLIM_BASE + resource * RLIM_ENTRY_SIZE, cur);
    wr64(signal_store, OFF_SIGNAL_RLIM_BASE + resource * RLIM_ENTRY_SIZE + 8, max);
}

static void reset_unit_state(void)
{
    oracle_unit_ignore_rlimit_data = 0;
    rust_unit_ignore_rlimit_data = 0;
    oracle_unit_may_expand_once = 0;
    rust_unit_may_expand_once = 0;
    oracle_unit_remap_once = 0;
    rust_unit_remap_once = 0;
}

static void reset_world(void)
{
    unsigned int i;
    memset(vmas, 0, sizeof(vmas));
    memset(files, 0, sizeof(files));
    memset(fops, 0, sizeof(fops));
    memset(inodes, 0, sizeof(inodes));
    memset(mappings, 0, sizeof(mappings));
    memset(mm_store, 0, sizeof(mm_store));
    memset(oldmm_store, 0, sizeof(oldmm_store));
    memset(task_store, 0, sizeof(task_store));
    memset(signal_store, 0, sizeof(signal_store));
    memset(uf_store, 0, sizeof(uf_store));
    memset(mt_store, 0, sizeof(mt_store));
    tree_clear();

    const_current_task = (uint64_t)(uintptr_t)task_store;
    wr64(task_store, OFF_TASK_MM, (uint64_t)(uintptr_t)mm_store);
    wr64(task_store, OFF_TASK_SIGNAL, (uint64_t)(uintptr_t)signal_store);
    wr32(task_store, OFF_TASK_PID, 4242);
    strcpy((char *)task_store + OFF_TASK_COMM, "mmapdiff");
    for (i = 0; i < 16; i++)
        set_rlimit(i, RLIM_INFINITY, RLIM_INFINITY);

    wr64(mm_store, OFF_MM_MMAP_BASE, 0x0000000040000000ULL);
    wr32(mm_store, OFF_MM_MAP_COUNT, 1);
    wr64(mm_store, OFF_MM_START_DATA, 0x10000000ULL);
    wr64(mm_store, OFF_MM_END_DATA, 0x10001000ULL);
    wr64(mm_store, OFF_MM_START_BRK, 0x11000000ULL);
    wr64(mm_store, OFF_MM_BRK, 0x11000000ULL);

    mmap_min_addr = 0x10000ULL;
    sysctl_max_map_count = 65530;
    sysctl_overcommit_memory = 0;
    sysctl_user_reserve_kbytes = 0x20000;
    sysctl_admin_reserve_kbytes = 0x2000;
    memset(boot_cpu_data, 0, sizeof(boot_cpu_data));
    memset(vm_committed_as, 0, sizeof(vm_committed_as));
    vm_committed_as_batch = 32;
    memset(vm_zone_stat, 0, sizeof(vm_zone_stat));
    memset(param_ops_bool, 0, sizeof(param_ops_bool));

    stack_guard_gap = 0x100000ULL;
    oracle_stack_guard_gap = 0x100000ULL;
    reset_unit_state();

    arch_gua_result = 0x0000000030000000ULL;
    arch_gua_topdown_result = 0x0000000038000000ULL;
    shmem_gua_result = 0x0000000034000000ULL;
    custom_gua_result = 0x0000000036000000ULL;
    unmapped_area_result = 0x0000000050000000ULL;
    unmapped_area_topdown_result = 0x0000000058000000ULL;
    cap_mmap_addr_result = 0;
    path_noexec_result = 0;
    can_do_mlock_result = true;
    execute_only_pkey_result = -1;
    mmap_region_use_result = false;
    mmap_region_result = 0;
    down_write_killable_result = 0;
    down_read_killable_result = 0;
    expand_downwards_result = 0;
    do_brk_flags_result = 0;
    do_vmi_munmap_result = 0;
    do_vmi_align_munmap_result = 0;
    vm_munmap_impl_result = 0;
    vm_mmap_pgoff_result = 0x77700000ULL;
    fget_result = files[0];
    vm_get_page_prot_result = 0x8000000000000000ULL;
    vma_wants_writenotify_result = false;
    install_special_result = vmas[15];
    cap_vm_enough_memory_result = 0;
    vm_enough_memory_result = 0;
    anon_vma_fork_result = 0;
    copy_page_range_result = 0;
    mt_dup_result = 0;
    mas_store_result = 0;
    mas_store_gfp_result = 0;
    populate_vma_page_range_result = 0;
    mm_populate_result = 0;

    /* Default file fixture: regular readable/writable file with exactly the
     * traditional mmap operation and no get_unmapped_area override. */
    for (i = 0; i < FILE_COUNT; i++) {
        wr32(files[i], OFF_FILE_F_MODE, FMODE_READ | FMODE_WRITE);
        wr64(files[i], OFF_FILE_F_OP, (uint64_t)(uintptr_t)fops[i]);
        wr64(files[i], OFF_FILE_F_MAPPING, (uint64_t)(uintptr_t)mappings[i]);
        wr64(files[i], OFF_FILE_F_INODE, (uint64_t)(uintptr_t)inodes[i]);
        wr64(fops[i], OFF_FOP_MMAP, 1); /* non-NULL without needing a host callback */
        wr16(inodes[i], OFF_INODE_I_MODE, S_IFREG | 0644);
    }

    event_count = 0;
    report_len = 0;
    report[0] = '\0';
}

static void append_mm_state(void)
{
    reportf("mm total=%llx data=%llx exec=%llx stack=%llx locked=%llx map_count=%x lockseq=%x flags=%x def=%llx brk=%llx\n",
            (unsigned long long)rd64(mm_store, OFF_MM_TOTAL_VM),
            (unsigned long long)rd64(mm_store, OFF_MM_DATA_VM),
            (unsigned long long)rd64(mm_store, OFF_MM_EXEC_VM),
            (unsigned long long)rd64(mm_store, OFF_MM_STACK_VM),
            (unsigned long long)rd64(mm_store, OFF_MM_LOCKED_VM),
            rd32(mm_store, OFF_MM_MAP_COUNT),
            rd32(mm_store, OFF_MM_LOCK_SEQ),
            rd32(mm_store, OFF_MM_FLAGS),
            (unsigned long long)rd64(mm_store, OFF_MM_DEF_FLAGS),
            (unsigned long long)rd64(mm_store, OFF_MM_BRK));
}

static void prepare_file(unsigned int idx, unsigned int fmode, bool use_mmap,
                         bool use_prepare, bool use_custom_gua)
{
    memset(files[idx], 0, STORE_SIZE);
    memset(fops[idx], 0, FOP_SIZE);
    memset(inodes[idx], 0, INODE_SIZE);
    wr32(files[idx], OFF_FILE_F_MODE, fmode);
    wr64(files[idx], OFF_FILE_F_OP, (uint64_t)(uintptr_t)fops[idx]);
    wr64(files[idx], OFF_FILE_F_MAPPING, (uint64_t)(uintptr_t)mappings[idx]);
    wr64(files[idx], OFF_FILE_F_INODE, (uint64_t)(uintptr_t)inodes[idx]);
    wr16(inodes[idx], OFF_INODE_I_MODE, S_IFREG | 0644);
    if (use_mmap)
        wr64(fops[idx], OFF_FOP_MMAP, 1);
    if (use_prepare)
        wr64(fops[idx], OFF_FOP_MMAP_PREPARE, 1);
    if (use_custom_gua)
        wr64(fops[idx], OFF_FOP_GET_UNMAPPED, (uint64_t)(uintptr_t)custom_get_unmapped_area);
}

/* -------------------------------------------------------------------------
 * Test-case implementations.  Each runs once against the oracle and once
 * against the Rust object after a full world reset.
 * ------------------------------------------------------------------------- */

typedef void (*case_fn)(bool oracle);
typedef void (*phase_fn)(bool oracle, unsigned int phase);

static void case_vm_stat_account(bool oracle)
{
    static const uint64_t flag_cases[] = {
        0,
        VM_WRITE,
        VM_EXEC,
        VM_WRITE | VM_EXEC,
        VM_WRITE | VM_SHARED,
        VM_WRITE | VM_GROWSDOWN,
        VM_EXEC | VM_GROWSDOWN,
        VM_SHARED | VM_GROWSDOWN,
    };
    static const int64_t np_cases[] = { 3, -2, 0, -7 };
    unsigned int i, j;
    for (i = 0; i < sizeof(flag_cases) / sizeof(flag_cases[0]); i++) {
        for (j = 0; j < sizeof(np_cases) / sizeof(np_cases[0]); j++) {
            uint64_t old_total = rd64(mm_store, OFF_MM_TOTAL_VM);
            wr64(mm_store, OFF_MM_TOTAL_VM, 11);
            wr64(mm_store, OFF_MM_DATA_VM, 22);
            wr64(mm_store, OFF_MM_EXEC_VM, 33);
            wr64(mm_store, OFF_MM_STACK_VM, 44);
            (void)old_total;
            if (oracle)
                oracle_vm_stat_account(mm_store, flag_cases[i], np_cases[j]);
            else
                vm_stat_account(mm_store, flag_cases[i], np_cases[j]);
            reportf("case vm_stat flags=%llx np=%lld total=%llx data=%llx exec=%llx stack=%llx\n",
                    (unsigned long long)flag_cases[i], (long long)np_cases[j],
                    (unsigned long long)rd64(mm_store, OFF_MM_TOTAL_VM),
                    (unsigned long long)rd64(mm_store, OFF_MM_DATA_VM),
                    (unsigned long long)rd64(mm_store, OFF_MM_EXEC_VM),
                    (unsigned long long)rd64(mm_store, OFF_MM_STACK_VM));
        }
    }
    append_events_to_report();
}

struct may_case {
    uint64_t total;
    uint64_t data;
    uint64_t npages;
    uint64_t flags;
    uint64_t as_cur;
    uint64_t data_cur;
    uint64_t data_max;
    int ignore;
    bool reset_once;
};

static void case_may_expand_vm(bool oracle)
{
    static const struct may_case cases[] = {
        { 10, 4, 5, VM_ACCOUNT, 100ULL << 12, 100ULL << 12, 100ULL << 12, 0, true },
        { 90, 0, 11, VM_ACCOUNT, 100ULL << 12, 100ULL << 12, 100ULL << 12, 0, true },
        { 1, 10, 5, VM_WRITE | VM_ACCOUNT, 1000ULL << 12, 20ULL << 12, 20ULL << 12, 0, true },
        { 1, 10, 11, VM_WRITE | VM_ACCOUNT, 1000ULL << 12, 20ULL << 12, 20ULL << 12, 0, true },
        { 1, 10, 11, VM_WRITE | VM_ACCOUNT, 1000ULL << 12, 20ULL << 12, 20ULL << 12, 0, false },
        { 1, 10, 11, VM_WRITE | VM_ACCOUNT, 1000ULL << 12, 20ULL << 12, 20ULL << 12, 1, true },
        { 1, 10, 11, VM_WRITE | VM_ACCOUNT, 1000ULL << 12, 0, 30ULL << 12, 0, true },
        { 1, 10, 31, VM_WRITE | VM_ACCOUNT, 1000ULL << 12, 0, 30ULL << 12, 0, true },
        { 1, 10, 100, VM_WRITE | VM_SHARED | VM_ACCOUNT, 1000ULL << 12, 1ULL << 12, 1ULL << 12, 0, true },
        { 1, 10, 100, VM_WRITE | VM_GROWSDOWN | VM_ACCOUNT, 1000ULL << 12, 1ULL << 12, 1ULL << 12, 0, true },
    };
    unsigned int i;
    for (i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
        const struct may_case *c = &cases[i];
        bool ret;
        wr64(mm_store, OFF_MM_TOTAL_VM, c->total);
        wr64(mm_store, OFF_MM_DATA_VM, c->data);
        set_rlimit(RLIMIT_AS, c->as_cur, c->as_cur);
        set_rlimit(RLIMIT_DATA, c->data_cur, c->data_max);
        oracle_unit_ignore_rlimit_data = (unsigned char)c->ignore;
        rust_unit_ignore_rlimit_data = (unsigned char)c->ignore;
        if (c->reset_once) {
            *may_expand_once_var(true) = 0;
            *may_expand_once_var(false) = 0;
        }
        if (oracle)
            ret = oracle_may_expand_vm(mm_store, &c->flags, c->npages);
        else
            ret = may_expand_vm(mm_store, &c->flags, c->npages);
        reportf("case may_expand i=%u ret=%u once=%u ignore=%u\n", i, ret,
                *may_expand_once_var(oracle),
                oracle ? oracle_unit_ignore_rlimit_data : rust_unit_ignore_rlimit_data);
    }
    append_events_to_report();
}

static void case_lock_helpers(bool oracle)
{
    static const uint32_t seqs[] = { 0, 1, 2, 0xfffffffeU, 0xffffffffU };
    unsigned int i;
    for (i = 0; i < sizeof(seqs) / sizeof(seqs[0]); i++) {
        wr32(mm_store, OFF_MM_LOCK_SEQ, seqs[i]);
        if (oracle) oracle_unit_mmap_write_lock(mm_store); else rust_unit_mmap_write_lock(mm_store);
        reportf("write_lock seq0=%x seq1=%x\n", seqs[i], rd32(mm_store, OFF_MM_LOCK_SEQ));

        wr32(mm_store, OFF_MM_LOCK_SEQ, seqs[i]);
        down_write_killable_result = 0;
        {
            int ret = oracle ? oracle_unit_mmap_write_lock_killable(mm_store)
                             : rust_unit_mmap_write_lock_killable(mm_store);
            reportf("write_lock_killable_ok seq0=%x ret=%d seq1=%x\n", seqs[i], ret,
                    rd32(mm_store, OFF_MM_LOCK_SEQ));
        }
        wr32(mm_store, OFF_MM_LOCK_SEQ, seqs[i]);
        down_write_killable_result = -EINTR;
        {
            int ret = oracle ? oracle_unit_mmap_write_lock_killable(mm_store)
                             : rust_unit_mmap_write_lock_killable(mm_store);
            reportf("write_lock_killable_fail seq0=%x ret=%d seq1=%x\n", seqs[i], ret,
                    rd32(mm_store, OFF_MM_LOCK_SEQ));
        }
        down_write_killable_result = 0;

        wr32(mm_store, OFF_MM_LOCK_SEQ, seqs[i]);
        if (oracle) oracle_unit_mmap_write_unlock(mm_store); else rust_unit_mmap_write_unlock(mm_store);
        reportf("write_unlock seq0=%x seq1=%x\n", seqs[i], rd32(mm_store, OFF_MM_LOCK_SEQ));

        wr32(mm_store, OFF_MM_LOCK_SEQ, seqs[i]);
        if (oracle) oracle_unit_vma_end_write_all(mm_store); else rust_unit_vma_end_write_all(mm_store);
        reportf("vma_end_write seq0=%x seq1=%x\n", seqs[i], rd32(mm_store, OFF_MM_LOCK_SEQ));
    }
    append_events_to_report();
}

static void case_mmap_read_lock_maybe_expand(bool oracle)
{
    struct scenario {
        bool write;
        uint64_t start;
        uint64_t addr;
        uint64_t vma_flags;
        int expand_ret;
        uint32_t seq;
    } cases[] = {
        { false, 0x2000, 0x1000, VM_GROWSDOWN, 0, 1 },
        { true, 0x2000, 0x2000, VM_GROWSDOWN, 0, 1 },
        { true, 0x2000, 0x1000, 0, 0, 1 },
        { true, 0x2000, 0x1000, VM_GROWSDOWN, -ENOMEM, 1 },
        { true, 0x2000, 0x1000, VM_GROWSDOWN, 0, 1 },
        { true, 0x2000, 0x1000, VM_GROWSDOWN, 0, 0xffffffffU },
    };
    unsigned int i;
    for (i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
        bool ret;
        memset(vmas[0], 0, STORE_SIZE);
        wr64(vmas[0], OFF_VMA_START, cases[i].start);
        wr64(vmas[0], OFF_VMA_END, cases[i].start + 0x3000);
        wr64(vmas[0], OFF_VMA_FLAGS, cases[i].vma_flags);
        wr32(mm_store, OFF_MM_LOCK_SEQ, cases[i].seq);
        expand_downwards_result = cases[i].expand_ret;
        if (oracle)
            ret = oracle_mmap_read_lock_maybe_expand(mm_store, vmas[0], cases[i].addr, cases[i].write);
        else
            ret = mmap_read_lock_maybe_expand(mm_store, vmas[0], cases[i].addr, cases[i].write);
        reportf("maybe_expand i=%u ret=%u seq=%x\n", i, ret, rd32(mm_store, OFF_MM_LOCK_SEQ));
    }
    append_events_to_report();
}

static void case_mt_clear_and_unacct(bool oracle)
{
    static const uint32_t mtflags[] = {
        0,
        MT_FLAGS_USE_RCU,
        MT_FLAGS_USE_RCU | MT_FLAGS_LOCK_EXTERN,
        MT_FLAGS_USE_RCU | 0x100,
        MT_FLAGS_USE_RCU | 0x200,
    };
    unsigned int i;
    for (i = 0; i < sizeof(mtflags) / sizeof(mtflags[0]); i++) {
        wr32(mt_store, OFF_MT_FLAGS, mtflags[i]);
        if (oracle) oracle_unit_mt_clear_in_rcu(mt_store); else rust_unit_mt_clear_in_rcu(mt_store);
        reportf("mt_clear flags0=%x flags1=%x\n", mtflags[i], rd32(mt_store, OFF_MT_FLAGS));
    }
    vm_committed_as_batch = 29;
    if (oracle) oracle_unit_vm_unacct_memory(5); else rust_unit_vm_unacct_memory(5);
    if (oracle) oracle_unit_vm_unacct_memory(-7); else rust_unit_vm_unacct_memory(-7);
    append_events_to_report();
}

static void case_vm_start_gap(bool oracle)
{
    static const uint64_t starts[] = { 0, 0x1000, 0x200000, 0xfffffffffffff000ULL };
    static const uint64_t flags[] = { 0, VM_GROWSDOWN };
    unsigned int i, j;
    for (i = 0; i < sizeof(starts) / sizeof(starts[0]); i++) {
        for (j = 0; j < sizeof(flags) / sizeof(flags[0]); j++) {
            uint64_t ret;
            memset(vmas[0], 0, STORE_SIZE);
            wr64(vmas[0], OFF_VMA_START, starts[i]);
            wr64(vmas[0], OFF_VMA_FLAGS, flags[j]);
            ret = oracle ? oracle_unit_vm_start_gap(vmas[0]) : rust_unit_vm_start_gap(vmas[0]);
            reportf("start_gap start=%llx flags=%llx ret=%llx\n",
                    (unsigned long long)starts[i], (unsigned long long)flags[j],
                    (unsigned long long)ret);
        }
    }
    append_events_to_report();
}

static void case_vma_pageprot_and_special(bool oracle)
{
    static const uint64_t flag_cases[] = {
        0, VM_SHARED, VM_WRITE, VM_SHARED | VM_WRITE,
        VM_READ | VM_EXEC, VM_SHARED | VM_WRITE | VM_EXEC,
    };
    unsigned int i;
    for (i = 0; i < sizeof(flag_cases) / sizeof(flag_cases[0]); i++) {
        memset(vmas[0], 0, STORE_SIZE);
        wr64(vmas[0], OFF_VMA_FLAGS, flag_cases[i]);
        wr64(vmas[0], OFF_VMA_PAGE_PROT, 0x0123456789abcdefULL);
        vm_get_page_prot_result = 0x8800000000000000ULL | (flag_cases[i] << 8);
        vma_wants_writenotify_result = (i & 1) != 0;
        if (oracle) oracle_vma_set_page_prot(vmas[0]); else vma_set_page_prot(vmas[0]);
        reportf("pageprot i=%u flags=%llx prot=%llx\n", i,
                (unsigned long long)flag_cases[i],
                (unsigned long long)rd64(vmas[0], OFF_VMA_PAGE_PROT));
    }

    for (i = 0; i < 4; i++) {
        bool ret;
        memset(vmas[1], 0, STORE_SIZE);
        wr64(vmas[1], OFF_VMA_PRIVATE, 0x51515151);
        wr64(vmas[1], OFF_VMA_OPS,
             (uint64_t)(uintptr_t)(oracle ? oracle_unit_special_mapping_vmops
                                           : rust_unit_special_mapping_vmops));
        if (i == 1)
            wr64(vmas[1], OFF_VMA_OPS, 0x1234);
        if (i == 2)
            wr64(vmas[1], OFF_VMA_PRIVATE, 0x51515152);
        if (i == 3) {
            wr64(vmas[1], OFF_VMA_OPS, 0x1234);
            wr64(vmas[1], OFF_VMA_PRIVATE, 0x51515152);
        }
        ret = oracle ? oracle_vma_is_special_mapping(vmas[1], (void *)0x51515151)
                     : vma_is_special_mapping(vmas[1], (void *)0x51515151);
        reportf("is_special i=%u ret=%u\n", i, ret);
    }

    install_special_result = vmas[15];
    {
        void *ret = oracle ? oracle__install_special_mapping(mm_store, 0x123000, 0x4000, VM_READ | VM_EXEC, (void *)0x51515151)
                           : _install_special_mapping(mm_store, 0x123000, 0x4000, VM_READ | VM_EXEC, (void *)0x51515151);
        reportf("install_special ret=%x\n", label_ptr(ret));
    }
    append_events_to_report();
}

static void fill_info(unsigned char *info, uint64_t flags, uint64_t len,
                      uint64_t low, uint64_t high, uint64_t mask,
                      uint64_t off, uint64_t gap)
{
    memset(info, 0xa5, 0x40);
    wr64(info, 0x00, flags);
    wr64(info, 0x08, len);
    wr64(info, 0x10, low);
    wr64(info, 0x18, high);
    wr64(info, 0x20, mask);
    wr64(info, 0x28, off);
    wr64(info, 0x30, gap);
}

static void case_vm_unmapped_area_dispatch(bool oracle)
{
    unsigned char info[0x40];
    unsigned int i;
    for (i = 0; i < 2; i++) {
        uint64_t ret;
        fill_info(info, i ? VM_UNMAPPED_AREA_TOPDOWN : 0, 0x3000, 0x100000,
                  0x80000000, 0xfff, 0x4000, 0x20000);
        ret = oracle ? oracle_vm_unmapped_area(info) : vm_unmapped_area(info);
        reportf("vm_unmapped i=%u ret=%llx\n", i, (unsigned long long)ret);
    }
    append_events_to_report();
}

static void case_mm_get_unmapped_area(bool oracle)
{
    unsigned int i;
    for (i = 0; i < 4; i++) {
        uint64_t ret;
        wr32(mm_store, OFF_MM_FLAGS, (i & 1) ? (1U << MMF_TOPDOWN_BIT) : 0);
        if (i < 2) {
            ret = oracle ? oracle_mm_get_unmapped_area(files[0], 0x111000, 0x4000, 7, MAP_PRIVATE)
                         : mm_get_unmapped_area(files[0], 0x111000, 0x4000, 7, MAP_PRIVATE);
        } else {
            ret = oracle ? oracle_mm_get_unmapped_area_vmaflags(files[0], 0x111000, 0x4000, 7,
                                                                 MAP_PRIVATE | MAP_FIXED, 0xdeadbeeff00d1234ULL)
                         : mm_get_unmapped_area_vmaflags(files[0], 0x111000, 0x4000, 7,
                                                          MAP_PRIVATE | MAP_FIXED, 0xdeadbeeff00d1234ULL);
        }
        reportf("mm_gua i=%u ret=%llx\n", i, (unsigned long long)ret);
    }
    append_events_to_report();
}

static void case___get_unmapped_area(bool oracle)
{
    struct scenario {
        unsigned int kind;
        uint64_t addr;
        uint64_t len;
        uint64_t pgoff;
        uint64_t flags;
        uint64_t vmaflags;
        uint64_t hook_result;
        int cap_ret;
        uint64_t tiflags;
        uint32_t personality;
    } cases[] = {
        { 0, 0x10000000, 0x2000, 5, MAP_PRIVATE, 0, 0x30000000, 0, 0, 0 },
        { 0, 0, TASK_SIZE_64 + PAGE_SIZE64, 0, MAP_PRIVATE, 0, 0x30000000, 0, 0, 0 },
        { 0, 0, 0x2000, 9, MAP_SHARED, 0, 0x34000000, 0, 0, 0 },
        { 1, 0, 0x2000, 9, MAP_PRIVATE, 0, 0x36000000, 0, 0, 0 },
        { 0, 0, 0x2000, 9, MAP_PRIVATE, 0, 0x30000001, 0, 0, 0 },
        { 0, 0, 0x2000, 9, MAP_PRIVATE, 0, TASK_SIZE_64 - 0x1000, 0, 0, 0 },
        { 0, 0, 0x2000, 9, MAP_PRIVATE, 0, 0x30000000, -EACCES, 0, 0 },
        { 0, 0, 0x2000, 9, MAP_PRIVATE, 0, 0x30000000, 0, 1ULL << TIF_ADDR32_BIT, 0 },
        { 0, 0, 0x2000, 9, MAP_PRIVATE, 0, 0xbfff0000, 0, 1ULL << TIF_ADDR32_BIT, ADDR_LIMIT_3GB },
    };
    unsigned int i;
    for (i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
        struct scenario *c = &cases[i];
        uint64_t ret;
        void *file = NULL;
        memset(task_store, 0, TASK_SIZE_STORE);
        wr64(task_store, OFF_TASK_MM, (uint64_t)(uintptr_t)mm_store);
        wr64(task_store, OFF_TASK_SIGNAL, (uint64_t)(uintptr_t)signal_store);
        wr64(task_store, OFF_TASK_TI_FLAGS, c->tiflags);
        wr32(task_store, OFF_TASK_PERSONALITY, c->personality);
        if (c->kind == 1) {
            prepare_file(0, FMODE_READ, true, false, true);
            file = files[0];
        } else {
            prepare_file(0, FMODE_READ, true, false, false);
        }
        arch_gua_result = c->hook_result;
        shmem_gua_result = c->hook_result;
        custom_gua_result = c->hook_result;
        cap_mmap_addr_result = c->cap_ret;
        if (oracle)
            ret = oracle___get_unmapped_area(file, c->addr, c->len, c->pgoff, c->flags, c->vmaflags);
        else
            ret = __get_unmapped_area(file, c->addr, c->len, c->pgoff, c->flags, c->vmaflags);
        reportf("__gua i=%u ret=%llx\n", i, (unsigned long long)ret);
    }
    append_events_to_report();
}

static void case_generic_unmapped_area(bool oracle)
{
    struct scenario {
        bool topdown;
        uint64_t hint;
        uint64_t len;
        uint64_t flags;
        int tree_kind;
        uint64_t first_ret;
        uint64_t second_ret;
    } cases[] = {
        { false, 0x20000000, 0x2000, MAP_FIXED, 0, 0, 0 },
        { false, 0x20000001, 0x2000, MAP_PRIVATE, 0, 0x50000000, 0 },
        { false, 0x1000, 0x2000, MAP_PRIVATE, 0, 0x50000000, 0 },
        { false, 0x20000000, 0x2000, MAP_PRIVATE, 1, 0x50000000, 0 },
        { false, 0x20003000, 0x2000, MAP_PRIVATE, 2, 0x50000000, 0 },
        { false, 0, 0x2000, MAP_PRIVATE, 0, 0x50000000, 0 },
        { false, 0, TASK_SIZE_64, MAP_PRIVATE, 0, 0x50000000, 0 },
        { true, 0, 0x2000, MAP_PRIVATE, 0, 0x58000000, 0 },
        { true, 0, 0x2000, MAP_PRIVATE, 0, 0x58000001, 0x50000000 },
        { true, 0x20000000, 0x2000, MAP_FIXED, 0, 0, 0 },
    };
    unsigned int i;
    for (i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
        struct scenario *c = &cases[i];
        uint64_t ret;
        tree_clear();
        if (c->tree_kind == 1)
            tree_add(0, 0x20000000, 0x20004000, 0);
        if (c->tree_kind == 2)
            tree_add(0, 0x20004000, 0x20008000, VM_GROWSDOWN);
        unmapped_area_result = c->first_ret;
        unmapped_area_topdown_result = c->first_ret;
        if (c->topdown)
            ret = oracle ? oracle_generic_get_unmapped_area_topdown(NULL, c->hint, c->len, 0, c->flags, 0)
                         : generic_get_unmapped_area_topdown(NULL, c->hint, c->len, 0, c->flags, 0);
        else
            ret = oracle ? oracle_generic_get_unmapped_area(NULL, c->hint, c->len, 0, c->flags, 0)
                         : generic_get_unmapped_area(NULL, c->hint, c->len, 0, c->flags, 0);
        if (c->topdown && (c->first_ret & PAGE_ALIGN_MASK64)) {
            /* The production fallback uses the same vm_unmapped_area extern;
             * switch the controlled bottom-up answer before it is consumed is
             * impossible inside the call, so first_ret intentionally encodes
             * the first answer.  The event transcript still validates both
             * invocations and their differing info fields. */
        }
        reportf("generic_gua i=%u ret=%llx\n", i, (unsigned long long)ret);
    }
    append_events_to_report();
}

static void case_lookup_functions(bool oracle)
{
    static const uint64_t addrs[] = { 0x500, 0x1000, 0x1800, 0x3000, 0x4fff, 0x5000, 0x9000 };
    unsigned int i;
    tree_add(0, 0x1000, 0x2000, 0);
    tree_add(1, 0x4000, 0x5000, VM_GROWSDOWN);
    tree_add(2, 0x7000, 0x8000, 0);
    for (i = 0; i < sizeof(addrs) / sizeof(addrs[0]); i++) {
        void *ret = oracle ? oracle_find_vma(mm_store, addrs[i]) : find_vma(mm_store, addrs[i]);
        reportf("find_vma addr=%llx ret=%x\n", (unsigned long long)addrs[i], label_ptr(ret));
    }
    {
        struct { uint64_t a, b; } ranges[] = {
            { 0, 0x1000 }, { 0, 0x1001 }, { 0x1800, 0x2000 },
            { 0x2000, 0x4000 }, { 0x4fff, 0x6000 }, { 0x8000, 0x9000 },
        };
        for (i = 0; i < sizeof(ranges) / sizeof(ranges[0]); i++) {
            void *ret = oracle ? oracle_find_vma_intersection(mm_store, ranges[i].a, ranges[i].b)
                               : find_vma_intersection(mm_store, ranges[i].a, ranges[i].b);
            reportf("find_intersection range=%llx-%llx ret=%x\n",
                    (unsigned long long)ranges[i].a, (unsigned long long)ranges[i].b, label_ptr(ret));
        }
    }
    for (i = 0; i < sizeof(addrs) / sizeof(addrs[0]); i++) {
        void *prev = (void *)0xdeadbeef;
        void *ret = oracle ? oracle_find_vma_prev(mm_store, addrs[i], &prev)
                           : find_vma_prev(mm_store, addrs[i], &prev);
        reportf("find_vma_prev addr=%llx ret=%x prev=%x\n",
                (unsigned long long)addrs[i], label_ptr(ret), label_ptr(prev));
    }
    append_events_to_report();
}

static void case_expand_and_find_extend(bool oracle)
{
    unsigned int i;
    expand_downwards_result = 0;
    for (i = 0; i < 2; i++) {
        int ret;
        expand_downwards_result = i ? -ENOMEM : 0;
        ret = oracle ? oracle_expand_stack_locked(vmas[0], 0x123000)
                     : expand_stack_locked(vmas[0], 0x123000);
        reportf("expand_stack_locked i=%u ret=%d\n", i, ret);
    }

    tree_clear();
    tree_add(0, 0x2000, 0x5000, 0);
    tree_add(1, 0x8000, 0xa000, VM_LOCKED);
    for (i = 0; i < 5; i++) {
        uint64_t addr;
        void *ret;
        expand_downwards_result = 0;
        switch (i) {
        case 0: addr = 0x1000; tree_clear(); break;
        case 1: addr = 0x3000; tree_add(0, 0x2000, 0x5000, 0); tree_add(1, 0x8000, 0xa000, VM_LOCKED); break;
        case 2: addr = 0x7000; expand_downwards_result = -ENOMEM; break;
        case 3: addr = 0x7000; break;
        case 4: addr = 0x9000; break;
        default: addr = 0; break;
        }
        ret = oracle ? oracle_find_extend_vma_locked(mm_store, addr)
                     : find_extend_vma_locked(mm_store, addr);
        reportf("find_extend i=%u addr=%llx ret=%x\n", i, (unsigned long long)addr, label_ptr(ret));
    }
    append_events_to_report();
}

static uint64_t call_do_mmap(bool oracle, void *file, uint64_t addr, uint64_t len,
                             uint64_t prot, uint64_t flags, uint64_t vmaflags,
                             uint64_t pgoff, uint64_t *populate)
{
    if (oracle)
        return oracle_do_mmap(file, addr, len, prot, flags, vmaflags, pgoff, populate, uf_store);
    return do_mmap(file, addr, len, prot, flags, vmaflags, pgoff, populate, uf_store);
}

static void case_do_mmap_validation(bool oracle)
{
    struct scenario {
        const char *name;
        bool use_file;
        uint64_t addr;
        uint64_t len;
        uint64_t prot;
        uint64_t flags;
        uint64_t vmaflags;
        uint64_t pgoff;
        int setup;
    } cases[] = {
        { "len0", false, 0, 0, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS, 0, 0, 0 },
        { "anon_private", false, 0, 1, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, 0, 0, 0 },
        { "anon_shared", false, 0, 0x3000, PROT_READ, MAP_SHARED | MAP_ANONYMOUS, 0, 99, 0 },
        { "anon_droppable", false, 0x22000000, 0x2000, PROT_READ, MAP_DROPPABLE | MAP_ANONYMOUS, 0, 99, 0 },
        { "invalid_type", false, 0, 0x2000, PROT_READ, 0x4 | MAP_ANONYMOUS, 0, 0, 0 },
        { "noreserve", false, 0, 0x2000, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, 0, 0, 0 },
        { "populate", false, 0, 0x2000, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS | MAP_POPULATE, 0, 0, 0 },
        { "nonblock_no_populate", false, 0, 0x2000, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NONBLOCK, 0, 0, 0 },
        { "locked", false, 0, 0x2000, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS | MAP_LOCKED, 0, 0, 0 },
        { "locked_denied", false, 0, 0x2000, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS | MAP_LOCKED, 0, 0, 1 },
        { "fixed_noreplace_free", false, 0x24000000, 0x2000, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED_NOREPLACE, 0, 0, 0 },
        { "fixed_noreplace_collision", false, 0x20000000, 0x2000, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED_NOREPLACE, 0, 0, 2 },
        { "file_private", true, 0, 0x2000, PROT_READ, MAP_PRIVATE, 0, 7, 0 },
        { "file_shared_write", true, 0, 0x2000, PROT_READ | PROT_WRITE, MAP_SHARED, 0, 7, 0 },
        { "file_shared_write_nowrite", true, 0, 0x2000, PROT_READ | PROT_WRITE, MAP_SHARED, 0, 7, 3 },
        { "file_shared_readonly", true, 0, 0x2000, PROT_READ, MAP_SHARED, 0, 7, 3 },
        { "file_noexec_exec", true, 0, 0x2000, PROT_READ | PROT_EXEC, MAP_PRIVATE, 0, 7, 4 },
        { "file_noexec_noexecprot", true, 0, 0x2000, PROT_READ, MAP_PRIVATE, 0, 7, 4 },
        { "file_no_mmapop", true, 0, 0x2000, PROT_READ, MAP_PRIVATE, 0, 7, 5 },
        { "file_both_mmapops", true, 0, 0x2000, PROT_READ, MAP_PRIVATE, 0, 7, 6 },
        { "file_prepare_only", true, 0, 0x2000, PROT_READ, MAP_PRIVATE, 0, 7, 7 },
        { "file_shared_validate_sync_denied", true, 0, 0x2000, PROT_READ, MAP_SHARED_VALIDATE | MAP_SYNC, 0, 7, 0 },
        { "file_shared_validate_sync_allowed", true, 0, 0x2000, PROT_READ, MAP_SHARED_VALIDATE | MAP_SYNC, 0, 7, 8 },
        { "file_shared_plain_sync_ignored", true, 0, 0x2000, PROT_READ, MAP_SHARED | MAP_SYNC, 0, 7, 0 },
        { "file_append_write", true, 0, 0x2000, PROT_READ | PROT_WRITE, MAP_SHARED, 0, 7, 9 },
        { "personality_read_implies_exec", false, 0, 0x2000, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS, 0, 0, 10 },
        { "exec_only_no_ospke", false, 0, 0x2000, PROT_EXEC, MAP_PRIVATE | MAP_ANONYMOUS, 0, 0, 0 },
        { "exec_only_ospke", false, 0, 0x2000, PROT_EXEC, MAP_PRIVATE | MAP_ANONYMOUS, 0, 0, 11 },
        { "hint_below_min_rounded", false, 0x100, 0x2000, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS, 0, 0, 0 },
        { "pgoff_overflow", false, 0, 0x2000, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS, 0, UINT64_MAX - 1, 0 },
        { "mapcount_exceeded", false, 0, 0x2000, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS, 0, 0, 12 },
        { "mmap_region_error", false, 0, 0x2000, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS, 0, 0, 13 },
    };
    unsigned int i;
    for (i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
        struct scenario *c = &cases[i];
        uint64_t populate = 0xaaaaaaaa55555555ULL;
        uint64_t ret;
        void *file = NULL;
        tree_clear();
        memset(task_store + OFF_TASK_PERSONALITY, 0, 4);
        memset(boot_cpu_data, 0, sizeof(boot_cpu_data));
        can_do_mlock_result = true;
        path_noexec_result = 0;
        mmap_region_use_result = false;
        mmap_region_result = 0;
        wr32(mm_store, OFF_MM_MAP_COUNT, 1);
        wr64(mm_store, OFF_MM_DEF_FLAGS, 0);
        sysctl_overcommit_memory = 0;
        execute_only_pkey_result = -1;
        prepare_file(0, FMODE_READ | FMODE_WRITE, true, false, false);

        switch (c->setup) {
        case 1: can_do_mlock_result = false; break;
        case 2: tree_add(0, 0x20000000, 0x20004000, 0); break;
        case 3: prepare_file(0, FMODE_READ, true, false, false); break;
        case 4: path_noexec_result = 1; break;
        case 5: prepare_file(0, FMODE_READ | FMODE_WRITE, false, false, false); break;
        case 6: prepare_file(0, FMODE_READ | FMODE_WRITE, true, true, false); break;
        case 7: prepare_file(0, FMODE_READ | FMODE_WRITE, false, true, false); break;
        case 8: wr32(fops[0], OFF_FOP_FLAGS, FOP_MMAP_SYNC); break;
        case 9: wr32(inodes[0], OFF_INODE_I_FLAGS, S_APPEND); break;
        case 10: wr32(task_store, OFF_TASK_PERSONALITY, READ_IMPLIES_EXEC); break;
        case 11: boot_cpu_data[0x70] |= 0x10; execute_only_pkey_result = 3; break;
        case 12: wr32(mm_store, OFF_MM_MAP_COUNT, 65531); sysctl_max_map_count = 65530; break;
        case 13: mmap_region_use_result = true; mmap_region_result = (uint64_t)-ENOMEM; break;
        default: break;
        }
        if (c->use_file)
            file = files[0];
        ret = call_do_mmap(oracle, file, c->addr, c->len, c->prot, c->flags,
                           c->vmaflags, c->pgoff, &populate);
        reportf("do_mmap %-36s ret=%llx populate=%llx\n", c->name,
                (unsigned long long)ret, (unsigned long long)populate);
    }
    append_events_to_report();
}

static void case_ksys_mmap_pgoff(bool oracle)
{
    struct scenario {
        uint64_t flags;
        int fget_mode;
        uint64_t ret;
    } cases[] = {
        { MAP_PRIVATE | MAP_ANONYMOUS, 0, 0x77700000 },
        { MAP_PRIVATE | MAP_ANONYMOUS | MAP_HUGETLB, 0, 0 },
        { MAP_PRIVATE, 1, 0x77700000 },
        { MAP_PRIVATE, 2, 0 },
        { MAP_PRIVATE | MAP_HUGETLB, 1, 0 },
    };
    unsigned int i;
    for (i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
        uint64_t ret;
        if (cases[i].fget_mode == 1)
            fget_result = files[0];
        else if (cases[i].fget_mode == 2)
            fget_result = NULL;
        else
            fget_result = files[0];
        vm_mmap_pgoff_result = cases[i].ret;
        ret = oracle ? oracle_ksys_mmap_pgoff(0x100000, 0x3000, PROT_READ, cases[i].flags, 9, 4)
                     : ksys_mmap_pgoff(0x100000, 0x3000, PROT_READ, cases[i].flags, 9, 4);
        reportf("ksys_mmap i=%u ret=%llx\n", i, (unsigned long long)ret);
    }
    append_events_to_report();
}

static void case_munmap_wrappers(bool oracle)
{
    int ret;
    vm_munmap_impl_result = -22;
    ret = oracle ? oracle_vm_munmap(0x123000, 0x4000) : vm_munmap(0x123000, 0x4000);
    reportf("vm_munmap ret=%d\n", ret);

    do_vmi_munmap_result = -13;
    ret = oracle ? oracle_do_munmap(mm_store, 0x223000, 0x5000, uf_store)
                 : do_munmap(mm_store, 0x223000, 0x5000, uf_store);
    reportf("do_munmap ret=%d\n", ret);

    {
        unsigned char regs[0xa8];
        long sret;
        memset(regs, 0, sizeof(regs));
        wr64(regs, 0x68, 0x323123); /* di */
        wr64(regs, 0x60, 0x6000);   /* si */
        vm_munmap_impl_result = -11;
        sret = oracle ? oracle___x64_sys_munmap(regs) : __x64_sys_munmap(regs);
        reportf("sys_munmap ret=%ld\n", sret);
    }
    append_events_to_report();
}

static void case_vm_brk_flags(bool oracle)
{
    struct scenario {
        uint64_t addr;
        uint64_t request;
        bool exec;
        int lock_ret;
        int munmap_ret;
        int brk_ret;
        uint64_t def;
        uint64_t arch_ret;
    } cases[] = {
        { 0x40000000, 0, false, 0, 0, 0, 0, 0x40000000 },
        { 0x40000000, 1, false, 0, 0, 0, 0, 0x40000000 },
        { 0x40000000, UINT64_MAX - 1, false, 0, 0, 0, 0, 0x40000000 },
        { 0x40000000, 0x2000, false, -EINTR, 0, 0, 0, 0x40000000 },
        { 0x40000000, 0x2000, false, 0, -ENOMEM, 0, 0, 0x40000000 },
        { 0x40000000, 0x2000, false, 0, 0, -ENOMEM, 0, 0x40000000 },
        { 0x40000000, 0x2000, false, 0, 0, 0, 0, 0x40000000 },
        { 0x40000000, 0x2000, true, 0, 0, 0, 0, 0x40000000 },
        { 0x40000000, 0x2000, false, 0, 0, 0, VM_LOCKED, 0x40000000 },
        { 0x40000000, 0x2000, false, 0, 0, 0, 0, (uint64_t)-ENOMEM },
    };
    unsigned int i;
    for (i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
        struct scenario *c = &cases[i];
        int ret;
        tree_clear();
        down_write_killable_result = c->lock_ret;
        do_vmi_munmap_result = c->munmap_ret;
        do_brk_flags_result = c->brk_ret;
        wr64(mm_store, OFF_MM_DEF_FLAGS, c->def);
        arch_gua_result = c->arch_ret;
        ret = oracle ? oracle_vm_brk_flags(c->addr, c->request, c->exec)
                     : vm_brk_flags(c->addr, c->request, c->exec);
        reportf("vm_brk i=%u ret=%d\n", i, ret);
    }
    append_events_to_report();
}

static void write_pt_regs(unsigned char *regs, uint64_t di, uint64_t si,
                          uint64_t dx, uint64_t r10, uint64_t r8, uint64_t r9)
{
    memset(regs, 0, 0xa8);
    wr64(regs, 0x68, di);
    wr64(regs, 0x60, si);
    wr64(regs, 0x58, dx);
    wr64(regs, 0x38, r10);
    wr64(regs, 0x48, r8);
    wr64(regs, 0x40, r9);
}

static void case_remap_file_pages(bool oracle)
{
    struct scenario {
        const char *name;
        uint64_t start;
        uint64_t size;
        uint64_t prot;
        uint64_t pgoff;
        uint64_t flags;
        int tree_kind;
        int write_lock_ret;
    } cases[] = {
        { "invalid_prot", 0x1000, 0x2000, 1, 0, 0, 0, 0 },
        { "wrap_range", 0xfffffffffffff000ULL, 0x2000, 0, 0, 0, 0, 0 },
        { "pgoff_overflow", 0x1000, 0x2000, 0, UINT64_MAX - 1, 0, 0, 0 },
        { "read_lock_fail", 0x1000, 0x2000, 0, 0, 0, 0, 0 },
        { "no_vma", 0x1000, 0x2000, 0, 0, 0, 0, 0 },
        { "private_vma", 0x1000, 0x2000, 0, 0, 0, 1, 0 },
        { "valid_one_vma", 0x1000, 0x2000, 0, 7, MAP_NONBLOCK, 2, 0 },
    };
    unsigned int i;
    for (i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
        struct scenario *c = &cases[i];
        unsigned char regs[0xa8];
        long ret;
        tree_clear();
        *remap_file_pages_once_var(true) = 0;
        *remap_file_pages_once_var(false) = 0;
        down_read_killable_result = 0;
        down_write_killable_result = c->write_lock_ret;
        prepare_file(0, FMODE_READ | FMODE_WRITE, true, false, false);
        if (c->tree_kind >= 1) {
            uint64_t fl = (c->tree_kind == 1 ? 0 : VM_SHARED) | VM_READ | VM_WRITE;
            tree_add(0, 0x1000, 0x3000, fl);
            wr64(vmas[0], OFF_VMA_FILE, (uint64_t)(uintptr_t)files[0]);
        }
        if (i == 3)
            down_read_killable_result = -EINTR;
        write_pt_regs(regs, c->start, c->size, c->prot, c->pgoff, c->flags, 0);
        ret = oracle ? oracle___x64_sys_remap_file_pages(regs)
                     : __x64_sys_remap_file_pages(regs);
        reportf("remap %-22s ret=%lx\n", c->name, (unsigned long)ret);
    }
    append_events_to_report();
}

static void case_do_sys_brk(bool oracle)
{
    struct scenario {
        const char *name;
        uint64_t brk;
        uint64_t curbrk;
        uint64_t startbrk;
        uint64_t rlim;
        int lock_ret;
        int align_ret;
        int brk_flags_ret;
        uint64_t def;
        int tree_kind;
    } cases[] = {
        { "below_min", 0x10000000, 0x11000000, 0x11000000, RLIM_INFINITY, 0, 0, 0, 0, 0 },
        { "lock_fail", 0x11002000, 0x11000000, 0x11000000, RLIM_INFINITY, -EINTR, 0, 0, 0, 0 },
        { "rlimit_fail", 0x11002000, 0x11000000, 0x11000000, 0x1000, 0, 0, 0, 0, 0 },
        { "same_page", 0x11000123, 0x11000000, 0x11000000, RLIM_INFINITY, 0, 0, 0, 0, 0 },
        { "shrink_no_vma", 0x11000000, 0x11002000, 0x11000000, RLIM_INFINITY, 0, 0, 0, 0, 0 },
        { "shrink_vma_fail", 0x11000000, 0x11002000, 0x11000000, RLIM_INFINITY, 0, -ENOMEM, 0, 0, 1 },
        { "shrink_vma_ok", 0x11000000, 0x11002000, 0x11000000, RLIM_INFINITY, 0, 0, 0, 0, 1 },
        { "expand_ok", 0x11002000, 0x11000000, 0x11000000, RLIM_INFINITY, 0, 0, 0, 0, 0 },
        { "expand_exec_populate", 0x11002000, 0x11000000, 0x11000000, RLIM_INFINITY, 0, 0, 0, VM_LOCKED, 0 },
        { "expand_brkflags_fail", 0x11002000, 0x11000000, 0x11000000, RLIM_INFINITY, 0, 0, -ENOMEM, 0, 0 },
    };
    unsigned int i;
    for (i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
        struct scenario *c = &cases[i];
        uint64_t ret;
        tree_clear();
        wr64(mm_store, OFF_MM_BRK, c->curbrk);
        wr64(mm_store, OFF_MM_START_BRK, c->startbrk);
        wr64(mm_store, OFF_MM_START_DATA, 0x10000000);
        wr64(mm_store, OFF_MM_END_DATA, 0x10001000);
        wr64(mm_store, OFF_MM_DEF_FLAGS, c->def);
        set_rlimit(RLIMIT_DATA, c->rlim, c->rlim);
        down_write_killable_result = c->lock_ret;
        do_vmi_align_munmap_result = c->align_ret;
        do_brk_flags_result = c->brk_flags_ret;
        arch_gua_result = 0x11000000;
        if (c->tree_kind == 1)
            tree_add(0, 0x11000000, 0x11002000, 0);
        ret = oracle ? oracle_unit___do_sys_brk(c->brk)
                     : rust_unit___do_sys_brk(c->brk);
        reportf("do_sys_brk %-22s ret=%llx mmbrk=%llx\n", c->name,
                (unsigned long long)ret,
                (unsigned long long)rd64(mm_store, OFF_MM_BRK));
    }
    append_events_to_report();
}

static void case_exit_mmap(bool oracle)
{
    tree_add(0, 0x1000, 0x2000, VM_ACCOUNT);
    tree_add(1, 0x3000, 0x5000, 0);
    tree_add(2, 0x6000, 0x7000, VM_ACCOUNT);
    wr32(mm_store + OFF_MM_MT, OFF_MT_FLAGS, MT_FLAGS_USE_RCU | MT_FLAGS_LOCK_EXTERN);
    vm_committed_as_batch = 32;
    if (oracle)
        oracle_exit_mmap(mm_store);
    else
        exit_mmap(mm_store);
    reportf("exit_mmap lockseq=%x ref0=%x ref1=%x ref2=%x\n",
            rd32(mm_store, OFF_MM_LOCK_SEQ),
            rd32(vmas[0], OFF_VMA_REFCNT),
            rd32(vmas[1], OFF_VMA_REFCNT),
            rd32(vmas[2], OFF_VMA_REFCNT));
    append_mm_state();
    append_events_to_report();
}

static void case_mmap_init(bool oracle)
{
    if (oracle) oracle_mmap_init(); else mmap_init();
    append_events_to_report();
}

/* -------------------------------------------------------------------------
 * Differential runner.
 * ------------------------------------------------------------------------- */

static void write_trace(FILE *f, const char *name, const char *buf)
{
    if (!f)
        return;
    fprintf(f, "===== %s =====\n%s", name, buf);
    fflush(f);
}

static void compare_case(const char *name, case_fn fn)
{
    static char oracle_report[REPORT_CAP];
    static char rust_report[REPORT_CAP];

    checks++;
    reset_world();
    reportf("case %s implementation=object\n", name);
    fn(true);
    if (report_len >= sizeof(oracle_report))
        report_len = sizeof(oracle_report) - 1;
    memcpy(oracle_report, report, report_len + 1);
    write_trace(oracle_trace_file, name, oracle_report);

    reset_world();
    reportf("case %s implementation=object\n", name);
    fn(false);
    if (report_len >= sizeof(rust_report))
        report_len = sizeof(rust_report) - 1;
    memcpy(rust_report, report, report_len + 1);
    write_trace(rust_trace_file, name, rust_report);

    if (strcmp(oracle_report, rust_report) != 0) {
        failures++;
        fprintf(stderr, "FAIL %s: oracle/rust semantic transcript mismatch\n", name);
        fprintf(stderr, "--- oracle ---\n%s\n--- rust ---\n%s\n", oracle_report, rust_report);
    } else {
        printf("PASS %s\n", name);
    }
}

int main(void)
{
    const char *oracle_path = getenv("MMAP_DIFF_ORACLE_TRACE");
    const char *rust_path = getenv("MMAP_DIFF_RUST_TRACE");

    /* x86-64 Linux userland normally has gsbase zero.  Make that explicit:
     * kernel current_task access is `%gs:const_current_task`, so with gsbase
     * zero it reads the controlled host variable of the same name. */
    syscall(SYS_arch_prctl, 0x1001 /* ARCH_SET_GS */, 0);

    if (oracle_path)
        oracle_trace_file = fopen(oracle_path, "w");
    if (rust_path)
        rust_trace_file = fopen(rust_path, "w");

    compare_case("vm_stat_account", case_vm_stat_account);
    compare_case("may_expand_vm", case_may_expand_vm);
    compare_case("lock_helpers", case_lock_helpers);
    compare_case("mmap_read_lock_maybe_expand", case_mmap_read_lock_maybe_expand);
    compare_case("mt_clear_and_unacct", case_mt_clear_and_unacct);
    compare_case("vm_start_gap", case_vm_start_gap);
    compare_case("vma_pageprot_and_special", case_vma_pageprot_and_special);
    compare_case("vm_unmapped_area_dispatch", case_vm_unmapped_area_dispatch);
    compare_case("mm_get_unmapped_area", case_mm_get_unmapped_area);
    compare_case("__get_unmapped_area", case___get_unmapped_area);
    compare_case("generic_unmapped_area", case_generic_unmapped_area);
    compare_case("lookup_functions", case_lookup_functions);
    compare_case("expand_and_find_extend", case_expand_and_find_extend);
    compare_case("do_mmap_validation", case_do_mmap_validation);
    compare_case("ksys_mmap_pgoff", case_ksys_mmap_pgoff);
    compare_case("munmap_wrappers", case_munmap_wrappers);
    compare_case("vm_brk_flags", case_vm_brk_flags);
    compare_case("remap_file_pages", case_remap_file_pages);
    compare_case("do_sys_brk", case_do_sys_brk);
    compare_case("exit_mmap", case_exit_mmap);
    compare_case("mmap_init", case_mmap_init);

    if (oracle_trace_file)
        fclose(oracle_trace_file);
    if (rust_trace_file)
        fclose(rust_trace_file);

    printf("MMAP_TARGETED_DIFFERENTIAL checks=%u failures=%u\n", checks, failures);
    return failures ? 1 : 0;
}
