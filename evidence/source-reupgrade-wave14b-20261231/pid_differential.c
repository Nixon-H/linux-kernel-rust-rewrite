// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential/state-machine harness for kernel/pid.
 *
 * The harness executes exact machine code from a renamed GCC oracle object
 * and the genuine Rust object.  It controls the small IDR/pidfs/slab/fd/RCU
 * execution environment, records semantic operation results (never raw object
 * addresses), and compares complete oracle/Rust transcripts.  Validation-only
 * tooling: neither renamed object copies nor this harness participates in the
 * kernel build.
 */
#define _GNU_SOURCE
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define ARRAY_SIZE(x) (sizeof(x) / sizeof((x)[0]))

#define ERRNO_EPERM 1
#define ERRNO_ESRCH 3
#define ERRNO_EBADF 9
#define ERRNO_EAGAIN 11
#define ERRNO_ENOMEM 12
#define ERRNO_EEXIST 17
#define ERRNO_EINVAL 22
#define ERRNO_ENOSPC 28
#define ERRNO_EMFILE 24
#define MAX_ERRNO 4095UL

#define PIDTYPE_PID 0U
#define PIDTYPE_TGID 1U
#define PIDTYPE_MAX 4U
#define PIDNS_ADDING (1U << 31)
#define RESERVED_PIDS 300
#define PIDFD_SELF_THREAD (-10000)
#define PIDFD_SELF_THREAD_GROUP (-10001)
#define PF_EXITING 4U
#define GFP_KERNEL 0xcc0U
#define GFP_ATOMIC 0x820U
#define O_CLOEXEC 02000000U

#define OFF_PID_COUNT 0x00UL
#define OFF_PID_LEVEL 0x04UL
#define OFF_PID_TASKS 0x30UL
#define OFF_PID_RCU 0x70UL
#define OFF_PID_NUMBERS 0x80UL
#define OFF_UPID_NR 0x00UL
#define OFF_UPID_NS 0x08UL
#define SIZE_UPID 0x10UL

#define OFF_NS_IDR 0x00UL
#define OFF_NS_PID_ALLOCATED 0x28UL
#define OFF_NS_CHILD_REAPER 0x30UL
#define OFF_NS_CACHEP 0x38UL
#define OFF_NS_LEVEL 0x40UL
#define OFF_NS_PID_MAX 0x44UL
#define OFF_NS_COMMON 0x80UL
#define OFF_IDR_XA_HEAD 0x08UL
#define OFF_IDR_NEXT 0x14UL

#define OFF_TASK_USAGE 0x28UL
#define OFF_TASK_FLAGS 0x2cUL
#define OFF_TASK_PID_NUMBER 0x448UL
#define OFF_TASK_THREAD_PID 0x4a8UL
#define OFF_TASK_PID_LINKS 0x4b0UL
#define OFF_TASK_SIGNAL 0x5d0UL
#define OFF_TASK_RCU 0x788UL
#define TASK_ALLOC_SIZE 0x800UL
#define OFF_SIGNAL_PIDS 0x88UL
#define SIGNAL_ALLOC_SIZE 0x300UL
#define OFF_FILE_FLAGS 0x28UL
#define FILE_ALLOC_SIZE 0x100UL
#define OFF_REG_DX 0x60UL
#define OFF_REG_SI 0x68UL
#define OFF_REG_DI 0x70UL

/* Percpu-style symbols used by exact object machine code.  The main
 * userspace thread has a zero GS base, so a non-PIC definition at its normal
 * absolute address is the storage addressed by the objects' %gs relocations. */
uint64_t const_current_task;
uint64_t __preempt_count;
unsigned int __num_possible_cpus = 2;

/* Boot objects referenced by both implementations' static initializers. */
unsigned char init_task[TASK_ALLOC_SIZE] __attribute__((aligned(64)));
unsigned char init_user_ns[0x200] __attribute__((aligned(64)));

/* -------------------------------------------------------------------------
 * Small semantic transcript machinery.  Raw pointers are intentionally not
 * printed; object identity is rendered through stable test labels.
 * ------------------------------------------------------------------------- */

#define REPORT_CAP (192U * 1024U)
#define EVENT_CAP 4096U

struct event {
    unsigned int code;
    int64_t a;
    int64_t b;
    int64_t c;
};

static struct event events[EVENT_CAP];
static size_t event_count;
static char report_buf[REPORT_CAP];
static size_t report_len;
static char printk_buf[4096];
static size_t printk_len;
static unsigned int checks;

enum {
    EV_CACHE_CREATE = 1,
    EV_CACHE_ALLOC = 2,
    EV_CACHE_FREE = 3,
    EV_IDR_PRELOAD = 4,
    EV_IDR_ALLOC = 5,
    EV_IDR_CYCLIC = 6,
    EV_IDR_FIND = 7,
    EV_IDR_NEXT = 8,
    EV_IDR_REMOVE = 9,
    EV_IDR_REPLACE = 10,
    EV_PIDFS_PREPARE = 11,
    EV_PIDFS_ADD = 12,
    EV_PIDFS_REMOVE = 13,
    EV_PIDFS_FREE = 14,
    EV_WAKE = 15,
    EV_CALL_RCU = 16,
    EV_NS_GET = 17,
    EV_NS_PUT = 18,
    EV_WAIT_INIT = 19,
    EV_SPIN_LOCK = 20,
    EV_SPIN_UNLOCK = 21,
    EV_PRINTK = 22,
    EV_WARN = 23,
    EV_PREEMPT_THUNK = 24,
    EV_FDGET = 25,
    EV_PIDFD_PID = 26,
    EV_PIDFD_PREPARE = 27,
    EV_FD_INSTALL = 28,
    EV_FGET_TASK = 29,
    EV_PTRACE = 30,
    EV_DOWN_READ = 31,
    EV_UP_READ = 32,
    EV_RECEIVE_FD = 33,
    EV_FPUT = 34,
    EV_TASK_RCU_PUT = 35,
};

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
    n = vsnprintf(report_buf + report_len, REPORT_CAP - report_len, fmt, ap);
    va_end(ap);
    if (n < 0)
        return;
    if ((size_t)n >= REPORT_CAP - report_len)
        report_len = REPORT_CAP - 1;
    else
        report_len += (size_t)n;
}

static void require_true(bool value, const char *what)
{
    checks++;
    if (!value) {
        fprintf(stderr, "harness invariant failed: %s\n", what);
        exit(2);
    }
}

static void reset_transcript(void)
{
    event_count = 0;
    report_len = 0;
    report_buf[0] = '\0';
    printk_len = 0;
    printk_buf[0] = '\0';
    __preempt_count = 0;
}

static void append_events(void)
{
    size_t i;

    reportf("events-count=%zu\n", event_count);
    for (i = 0; i < event_count && i < EVENT_CAP; i++) {
        reportf("event[%zu]=%u:%lld:%lld:%lld\n", i, events[i].code,
                (long long)events[i].a, (long long)events[i].b,
                (long long)events[i].c);
    }
    reportf("printk='%s'\n", printk_buf);
}

/* -------------------------------------------------------------------------
 * Memory helpers for exact kernel object layouts.
 * ------------------------------------------------------------------------- */

static uint32_t rd32(void *base, size_t off)
{
    uint32_t v;
    memcpy(&v, (unsigned char *)base + off, sizeof(v));
    return v;
}

static uint64_t rd64(void *base, size_t off)
{
    uint64_t v;
    memcpy(&v, (unsigned char *)base + off, sizeof(v));
    return v;
}

static void wr32(void *base, size_t off, uint32_t v)
{
    memcpy((unsigned char *)base + off, &v, sizeof(v));
}

static void wr64(void *base, size_t off, uint64_t v)
{
    memcpy((unsigned char *)base + off, &v, sizeof(v));
}

static void *rdptr(void *base, size_t off)
{
    return (void *)(uintptr_t)rd64(base, off);
}

static void wrptr(void *base, size_t off, void *ptr)
{
    wr64(base, off, (uint64_t)(uintptr_t)ptr);
}

static int pid_level(void *pid)
{
    return (int)rd32(pid, OFF_PID_LEVEL);
}

static int pid_nr_at(void *pid, unsigned int level)
{
    return (int)rd32(pid, OFF_PID_NUMBERS + level * SIZE_UPID + OFF_UPID_NR);
}

static void *pid_ns_at(void *pid, unsigned int level)
{
    return rdptr(pid, OFF_PID_NUMBERS + level * SIZE_UPID + OFF_UPID_NS);
}

static int pid_nr0(void *pid)
{
    return pid_nr_at(pid, 0);
}

static int pid_count(void *pid)
{
    return (int)rd32(pid, OFF_PID_COUNT);
}

static bool pid_list_empty(void *pid, unsigned int type)
{
    return rdptr(pid, OFF_PID_TASKS + type * 8UL) == NULL;
}

static int task_usage(void *task)
{
    return (int)rd32(task, OFF_TASK_USAGE);
}

static void *new_task(void)
{
    void *task = calloc(1, TASK_ALLOC_SIZE);
    void *signal = calloc(1, SIGNAL_ALLOC_SIZE);

    require_true(task != NULL && signal != NULL, "task allocation");
    wr32(task, OFF_TASK_USAGE, 1);
    wrptr(task, OFF_TASK_SIGNAL, signal);
    return task;
}

static void set_current_pid(void *task, void *pid)
{
    wrptr(task, OFF_TASK_THREAD_PID, pid);
    wr32(task, OFF_TASK_PID_NUMBER, (uint32_t)(pid ? pid_nr0(pid) : 0));
}

static long ptr_err_value(const void *ptr)
{
    return (long)(intptr_t)ptr;
}

static bool is_err_ptr_value(const void *ptr)
{
    return (uintptr_t)ptr >= (uintptr_t)-MAX_ERRNO;
}

static const char *ptr_token(const void *ptr)
{
    if (ptr == NULL)
        return "null";
    if (is_err_ptr_value(ptr))
        return "err";
    return "obj";
}

/* -------------------------------------------------------------------------
 * Slab-cache stub.  Cache objects are private harness allocations; the first
 * qword stores object size and the second stores creation flags.
 * ------------------------------------------------------------------------- */

struct harness_cache {
    unsigned int size;
    unsigned int flags;
    unsigned int align;
    unsigned int ctor_present;
    const char *name;
};

static unsigned int last_cache_size;
static unsigned int last_cache_flags;
static unsigned int last_cache_align;
static unsigned int cache_create_count;
static unsigned int cache_alloc_count;
static unsigned int cache_free_count;

void *__kmem_cache_create_args(const char *name, unsigned int object_size,
                               void *args, unsigned int flags)
{
    struct harness_cache *cache = calloc(1, sizeof(*cache));

    require_true(cache != NULL, "cache allocation");
    cache->size = object_size;
    cache->flags = flags;
    cache->align = rd32(args, 0);
    cache->ctor_present = rd64(args, 0x18) != 0;
    cache->name = name;
    cache_create_count++;
    last_cache_size = object_size;
    last_cache_flags = flags;
    last_cache_align = cache->align;
    record_event(EV_CACHE_CREATE, object_size, flags, cache->align);
    return cache;
}

void *kmem_cache_alloc_noprof(void *cachep, unsigned int flags)
{
    struct harness_cache *cache = cachep;
    void *obj;

    require_true(cache != NULL && cache->size >= 0x90, "pid cache validity");
    obj = calloc(1, cache->size);
    cache_alloc_count++;
    record_event(EV_CACHE_ALLOC, cache->size, flags, obj != NULL);
    return obj;
}

void kmem_cache_free(void *cachep, void *obj)
{
    struct harness_cache *cache = cachep;

    require_true(cache != NULL, "free cache validity");
    cache_free_count++;
    record_event(EV_CACHE_FREE, cache ? cache->size : 0, obj != NULL, 0);
    free(obj);
}

/* -------------------------------------------------------------------------
 * IDR stub.  xa_head is harness-private shadow storage in this host-only
 * environment.  `used` distinguishes upstream's NULL allocation placeholder
 * from an empty slot; `values` is the later idr_replace-visible object.
 * ------------------------------------------------------------------------- */

#define IDR_CAPACITY 40000U

struct idr_shadow {
    uintptr_t *values;
    unsigned char *used;
};

static int inject_idr_enomore_once;

static struct idr_shadow *idr_shadow_for(void *idr, bool create)
{
    struct idr_shadow *shadow = rdptr(idr, OFF_IDR_XA_HEAD);

    if (shadow || !create)
        return shadow;
    shadow = calloc(1, sizeof(*shadow));
    require_true(shadow != NULL, "idr shadow allocation");
    shadow->values = calloc(IDR_CAPACITY, sizeof(uintptr_t));
    shadow->used = calloc(IDR_CAPACITY, 1);
    require_true(shadow->values != NULL && shadow->used != NULL, "idr slots");
    wrptr(idr, OFF_IDR_XA_HEAD, shadow);
    return shadow;
}

static void idr_release_shadow_if_empty(void *idr)
{
    struct idr_shadow *shadow = rdptr(idr, OFF_IDR_XA_HEAD);
    size_t i;

    if (!shadow)
        return;
    for (i = 0; i < IDR_CAPACITY; i++) {
        if (shadow->used[i])
            return;
    }
    free(shadow->values);
    free(shadow->used);
    free(shadow);
    wrptr(idr, OFF_IDR_XA_HEAD, NULL);
}

void idr_preload(unsigned int gfp)
{
    /* Upstream idr_preload() itself enters the preempt-disabled critical
     * section closed by the object's inlined idr_preload_end(). */
    __preempt_count++;
    record_event(EV_IDR_PRELOAD, gfp, 0, 0);
}

static int idr_alloc_common(void *idr, void *ptr, int start, int end,
                            bool cyclic, unsigned int gfp)
{
    struct idr_shadow *shadow;
    int first;
    int scan;
    int cursor;
    unsigned int next;

    record_event(cyclic ? EV_IDR_CYCLIC : EV_IDR_ALLOC, start, end, gfp);
    if (inject_idr_enomore_once) {
        inject_idr_enomore_once--;
        return -ERRNO_ENOMEM;
    }
    if (start < 0)
        start = 0;
    if (end <= start || start >= (int)IDR_CAPACITY)
        return -ERRNO_ENOSPC;
    if (end > (int)IDR_CAPACITY)
        end = (int)IDR_CAPACITY;
    shadow = idr_shadow_for(idr, true);
    next = rd32(idr, OFF_IDR_NEXT);
    first = -1;

    if (cyclic) {
        cursor = (int)next;
        if (cursor < start || cursor >= end)
            cursor = start;
        for (scan = cursor; scan < end; scan++) {
            if (!shadow->used[scan]) {
                first = scan;
                break;
            }
        }
        if (first < 0) {
            for (scan = start; scan < cursor; scan++) {
                if (!shadow->used[scan]) {
                    first = scan;
                    break;
                }
            }
        }
    } else {
        for (scan = start; scan < end; scan++) {
            if (!shadow->used[scan]) {
                first = scan;
                break;
            }
        }
    }
    if (first < 0)
        return -ERRNO_ENOSPC;

    shadow->used[first] = 1;
    shadow->values[first] = (uintptr_t)ptr;
    if (cyclic) {
        int after = first + 1;
        if (after >= end)
            after = start;
        wr32(idr, OFF_IDR_NEXT, (unsigned int)after);
    }
    return first;
}

int idr_alloc(void *idr, void *ptr, int start, int end, unsigned int gfp)
{
    return idr_alloc_common(idr, ptr, start, end, false, gfp);
}

int idr_alloc_cyclic(void *idr, void *ptr, int start, int end, unsigned int gfp)
{
    return idr_alloc_common(idr, ptr, start, end, true, gfp);
}

void *idr_find(const void *idr, unsigned long id)
{
    struct idr_shadow *shadow = rdptr((void *)idr, OFF_IDR_XA_HEAD);

    record_event(EV_IDR_FIND, (int64_t)id, 0, 0);
    if (!shadow || id >= IDR_CAPACITY || !shadow->used[id])
        return NULL;
    return (void *)shadow->values[id];
}

void *idr_get_next(void *idr, int *nextid)
{
    struct idr_shadow *shadow = rdptr(idr, OFF_IDR_XA_HEAD);
    int start = *nextid;
    int i;

    record_event(EV_IDR_NEXT, start, 0, 0);
    if (!shadow)
        return NULL;
    if (start < 0)
        start = 0;
    for (i = start; i < (int)IDR_CAPACITY; i++) {
        if (shadow->used[i] && shadow->values[i]) {
            *nextid = i;
            return (void *)shadow->values[i];
        }
    }
    return NULL;
}

void *idr_remove(void *idr, unsigned long id)
{
    struct idr_shadow *shadow = rdptr(idr, OFF_IDR_XA_HEAD);
    void *old = NULL;

    record_event(EV_IDR_REMOVE, (int64_t)id, 0, 0);
    if (shadow && id < IDR_CAPACITY && shadow->used[id]) {
        old = (void *)shadow->values[id];
        shadow->used[id] = 0;
        shadow->values[id] = 0;
    }
    idr_release_shadow_if_empty(idr);
    return old;
}

void *idr_replace(void *idr, void *ptr, unsigned long id)
{
    struct idr_shadow *shadow = idr_shadow_for(idr, true);
    void *old = NULL;

    record_event(EV_IDR_REPLACE, (int64_t)id, ptr != NULL, 0);
    if (id >= IDR_CAPACITY)
        return (void *)(intptr_t)-ERRNO_ENOMEM;
    if (shadow->used[id])
        old = (void *)shadow->values[id];
    shadow->used[id] = 1;
    shadow->values[id] = (uintptr_t)ptr;
    return old;
}

/* -------------------------------------------------------------------------
 * pidfs, RCU, namespace, locking, printk and task externs.
 * ------------------------------------------------------------------------- */

static int pidfs_fail_once;
static unsigned int pidfs_prepare_count;
static unsigned int pidfs_add_count;
static unsigned int pidfs_remove_count;
static unsigned int pidfs_free_count;

void pidfs_prepare_pid(void *pid)
{
    (void)pid;
    pidfs_prepare_count++;
    record_event(EV_PIDFS_PREPARE, 0, 0, 0);
}

int pidfs_add_pid(void *pid)
{
    pidfs_add_count++;
    record_event(EV_PIDFS_ADD, pid_nr0(pid), 0, 0);
    if (pidfs_fail_once) {
        pidfs_fail_once--;
        return -ERRNO_ENOMEM;
    }
    return 0;
}

void pidfs_remove_pid(void *pid)
{
    pidfs_remove_count++;
    record_event(EV_PIDFS_REMOVE, pid_nr0(pid), 0, 0);
}

void pidfs_free_pid(void *pid)
{
    (void)pid;
    pidfs_free_count++;
    record_event(EV_PIDFS_FREE, 0, 0, 0);
}

void wake_up_process(void *task)
{
    record_event(EV_WAKE, task != NULL, task ? rd32(task, OFF_TASK_PID_NUMBER) : 0, 0);
}

void call_rcu(void *head, void (*func)(void *))
{
    record_event(EV_CALL_RCU, func != NULL, 0, 0);
    func(head);
}

void __put_task_struct_rcu_cb(void *head)
{
    (void)head;
    record_event(EV_TASK_RCU_PUT, 0, 0, 0);
}

void __ns_ref_active_get(void *nscommon)
{
    (void)nscommon;
    record_event(EV_NS_GET, 0, 0, 0);
}

void __ns_ref_active_put(void *nscommon)
{
    (void)nscommon;
    record_event(EV_NS_PUT, 0, 0, 0);
}

void __init_waitqueue_head(void *head, const char *name, void *key)
{
    (void)head;
    (void)key;
    record_event(EV_WAIT_INIT, name && strcmp(name, "&pid->wait_pidfd") == 0, 0, 0);
}

void _raw_spin_lock(void *lock)
{
    (void)lock;
    record_event(EV_SPIN_LOCK, 0, 0, 0);
}

void _raw_spin_unlock(void *lock)
{
    (void)lock;
    record_event(EV_SPIN_UNLOCK, 0, 0, 0);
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

void refcount_warn_saturate(void *refcount, int type)
{
    (void)refcount;
    record_event(EV_WARN, type, 0, 0);
}

void harness_preempt_schedule_body(void)
{
    record_event(EV_PREEMPT_THUNK, 0, 0, 0);
}

/* The upstream x86 thunk is deliberately not a normal C ABI function: it
 * saves/restores all caller-saved integer registers around preempt_schedule()
 * because rcu_read_unlock()'s inline asm does not expose the hidden call to
 * compiler register allocation.  The harness must preserve that exact thunk
 * contract; otherwise oracle return values in %rax are observably clobbered. */
__asm__(
    ".text\n"
    ".globl preempt_schedule_thunk\n"
    ".type preempt_schedule_thunk,@function\n"
    "preempt_schedule_thunk:\n"
    "pushq %rbp\n"
    "movq %rsp, %rbp\n"
    "pushq %rdi\n"
    "pushq %rsi\n"
    "pushq %rdx\n"
    "pushq %rcx\n"
    "pushq %rax\n"
    "pushq %r8\n"
    "pushq %r9\n"
    "pushq %r10\n"
    "pushq %r11\n"
    "subq $8, %rsp\n"
    "call harness_preempt_schedule_body\n"
    "addq $8, %rsp\n"
    "popq %r11\n"
    "popq %r10\n"
    "popq %r9\n"
    "popq %r8\n"
    "popq %rax\n"
    "popq %rcx\n"
    "popq %rdx\n"
    "popq %rsi\n"
    "popq %rdi\n"
    "popq %rbp\n"
    "ret\n"
    ".size preempt_schedule_thunk,.-preempt_schedule_thunk\n"
);

/* -------------------------------------------------------------------------
 * fd/pidfd/ptrace stubs.  fd numbers are small integers in a fixed table.
 * ------------------------------------------------------------------------- */

#define FD_TABLE_SIZE 64
#define REMOTE_FD_NUMBER 77

struct fd_word {
    unsigned long word;
};

struct file_shadow {
    void *pid;
    bool is_pidfd;
    unsigned int prepare_flags;
    int remote_fd;
};

static void *fd_files[FD_TABLE_SIZE];
static struct file_shadow file_shadows[FD_TABLE_SIZE];
static unsigned int fd_install_count;
static unsigned int fget_task_count;
static unsigned int receive_fd_count;
static unsigned int fput_count;
static int next_fd = 3;
static bool ptrace_allowed = true;
static int down_read_result;

static int allocate_fd_unlocked(void *file)
{
    int i;

    for (i = next_fd; i < FD_TABLE_SIZE; i++) {
        if (!fd_files[i]) {
            fd_files[i] = file;
            next_fd = i + 1;
            return i;
        }
    }
    for (i = 3; i < FD_TABLE_SIZE; i++) {
        if (!fd_files[i]) {
            fd_files[i] = file;
            next_fd = i + 1;
            return i;
        }
    }
    return -ERRNO_EMFILE;
}

static void reset_fd_state(void)
{
    int i;

    for (i = 0; i < FD_TABLE_SIZE; i++) {
        if (fd_files[i])
            free(fd_files[i]);
        fd_files[i] = NULL;
        memset(&file_shadows[i], 0, sizeof(file_shadows[i]));
    }
    next_fd = 3;
    fd_install_count = 0;
    fget_task_count = 0;
    receive_fd_count = 0;
    fput_count = 0;
    ptrace_allowed = true;
    down_read_result = 0;
}

struct fd_word fdget(unsigned int fd)
{
    struct fd_word out = { 0 };

    record_event(EV_FDGET, fd, 0, 0);
    if (fd < FD_TABLE_SIZE && fd_files[fd])
        out.word = (unsigned long)(uintptr_t)fd_files[fd];
    return out;
}

void *pidfd_pid(const void *file)
{
    int i;

    record_event(EV_PIDFD_PID, file != NULL, 0, 0);
    for (i = 0; i < FD_TABLE_SIZE; i++) {
        if (fd_files[i] == file && file_shadows[i].is_pidfd)
            return file_shadows[i].pid;
    }
    /* A mapped file may already have been removed from the fd table while
     * still referenced by fdget/fput.  Search all shadows as a fallback. */
    for (i = 0; i < FD_TABLE_SIZE; i++) {
        if (file_shadows[i].is_pidfd && file_shadows[i].pid &&
            (uintptr_t)file_shadows[i].pid != (uintptr_t)-1 &&
            fd_files[i] == file)
            return file_shadows[i].pid;
    }
    return (void *)(intptr_t)-ERRNO_EBADF;
}

int pidfd_prepare(void *pid, unsigned int flags, void **ret_file)
{
    void *file = calloc(1, FILE_ALLOC_SIZE);
    int fd;

    record_event(EV_PIDFD_PREPARE, pid_nr0(pid), flags, 0);
    require_true(file != NULL, "pidfd file allocation");
    wr32(file, OFF_FILE_FLAGS, flags);
    fd = allocate_fd_unlocked(file);
    if (fd < 0) {
        free(file);
        return fd;
    }
    file_shadows[fd].pid = pid;
    file_shadows[fd].is_pidfd = true;
    file_shadows[fd].prepare_flags = flags;
    *ret_file = file;
    return fd;
}

void fd_install(unsigned int fd, void *file)
{
    (void)file;
    fd_install_count++;
    record_event(EV_FD_INSTALL, fd, file != NULL, 0);
}

void *fget_task(void *task, unsigned int fd)
{
    void *file;

    (void)task;
    fget_task_count++;
    record_event(EV_FGET_TASK, fd, 0, 0);
    if (fd != REMOTE_FD_NUMBER)
        return NULL;
    file = calloc(1, FILE_ALLOC_SIZE);
    require_true(file != NULL, "remote file allocation");
    wr32(file, OFF_FILE_FLAGS, 0x1234);
    return file;
}

int ptrace_may_access(void *task, unsigned int mode)
{
    (void)task;
    record_event(EV_PTRACE, mode, ptrace_allowed, 0);
    return ptrace_allowed;
}

int down_read_killable(void *sem)
{
    (void)sem;
    record_event(EV_DOWN_READ, down_read_result, 0, 0);
    return down_read_result;
}

void up_read(void *sem)
{
    (void)sem;
    record_event(EV_UP_READ, 0, 0, 0);
}

static void *remote_files[8];
static size_t remote_file_count;

int receive_fd(void *file, int *ufd, unsigned int o_flags)
{
    int fd;

    (void)ufd;
    receive_fd_count++;
    record_event(EV_RECEIVE_FD, o_flags, 0, 0);
    fd = allocate_fd_unlocked(file);
    if (fd >= 0 && remote_file_count < ARRAY_SIZE(remote_files))
        remote_files[remote_file_count++] = file;
    return fd;
}

void fput(void *file)
{
    int i;

    fput_count++;
    record_event(EV_FPUT, file != NULL, 0, 0);
    for (i = 0; i < FD_TABLE_SIZE; i++) {
        if (fd_files[i] == file) {
            /* Keep pidfd files allocated until reset: a second lookup in the
             * scripted sequence may still hold a semantic reference. */
            return;
        }
    }
    free(file);
}

/* -------------------------------------------------------------------------
 * Object entry points.  Oracle definitions are renamed by objcopy in copies;
 * Rust definitions retain upstream names.
 * ------------------------------------------------------------------------- */

extern unsigned char oracle_init_pid_ns[];
extern unsigned char oracle_init_struct_pid[];
extern void oracle_put_pid(void *);
extern void *oracle_find_pid_ns(int, void *);
extern void *oracle_find_vpid(int);
extern void *oracle_pid_task(void *, unsigned int);
extern void *oracle_get_task_pid(void *, unsigned int);
extern void *oracle_get_pid_task(void *, unsigned int);
extern void *oracle_find_get_pid(int);
extern int oracle_pid_nr_ns(void *, void *);
extern int oracle_pid_vnr(void *);
extern int oracle___task_pid_nr_ns(void *, unsigned int, void *);
extern void *oracle_task_active_pid_ns(void *);
extern void *oracle_find_ge_pid(int, void *);
extern void *oracle_alloc_pid(void *, int *, size_t);
extern void oracle_free_pid(void *);
extern void oracle_free_pids(void **);
extern void oracle_disable_pid_allocation(void *);
extern void oracle_attach_pid(void *, unsigned int);
extern void oracle_detach_pid(void **, void *, unsigned int);
extern void oracle_change_pid(void **, void *, unsigned int, void *);
extern void oracle_exchange_tids(void *, void *);
extern void oracle_transfer_pid(void *, void *, unsigned int);
extern void *oracle_find_task_by_pid_ns(int, void *);
extern void *oracle_find_task_by_vpid(int);
extern void *oracle_find_get_task_by_vpid(int);
extern void *oracle_pidfd_get_pid(unsigned int, unsigned int *);
extern void *oracle_pidfd_get_task(int, unsigned int *);
extern long oracle___x64_sys_pidfd_open(void *);
extern int oracle_register_pidns_sysctls(void *);
extern void oracle_unregister_pidns_sysctls(void *);
extern void oracle_pid_idr_init(void);
extern long oracle___x64_sys_pidfd_getfd(void *);

extern unsigned char init_pid_ns[];
extern unsigned char init_struct_pid[];
extern void put_pid(void *);
extern void *find_pid_ns(int, void *);
extern void *find_vpid(int);
extern void *pid_task(void *, unsigned int);
extern void *get_task_pid(void *, unsigned int);
extern void *get_pid_task(void *, unsigned int);
extern void *find_get_pid(int);
extern int pid_nr_ns(void *, void *);
extern int pid_vnr(void *);
extern int __task_pid_nr_ns(void *, unsigned int, void *);
extern void *task_active_pid_ns(void *);
extern void *find_ge_pid(int, void *);
extern void *alloc_pid(void *, int *, size_t);
extern void free_pid(void *);
extern void free_pids(void **);
extern void disable_pid_allocation(void *);
extern void attach_pid(void *, unsigned int);
extern void detach_pid(void **, void *, unsigned int);
extern void change_pid(void **, void *, unsigned int, void *);
extern void exchange_tids(void *, void *);
extern void transfer_pid(void *, void *, unsigned int);
extern void *find_task_by_pid_ns(int, void *);
extern void *find_task_by_vpid(int);
extern void *find_get_task_by_vpid(int);
extern void *pidfd_get_pid(unsigned int, unsigned int *);
extern void *pidfd_get_task(int, unsigned int *);
extern long __x64_sys_pidfd_open(void *);
extern int register_pidns_sysctls(void *);
extern void unregister_pidns_sysctls(void *);
extern void pid_idr_init(void);
extern long __x64_sys_pidfd_getfd(void *);

struct impl_api {
    const char *name;
    unsigned char *ns;
    unsigned char *initpid;
    void (*put_pid)(void *);
    void *(*find_pid_ns)(int, void *);
    void *(*find_vpid)(int);
    void *(*pid_task)(void *, unsigned int);
    void *(*get_task_pid)(void *, unsigned int);
    void *(*get_pid_task)(void *, unsigned int);
    void *(*find_get_pid)(int);
    int (*pid_nr_ns)(void *, void *);
    int (*pid_vnr)(void *);
    int (*task_pid_nr_ns)(void *, unsigned int, void *);
    void *(*task_active_pid_ns)(void *);
    void *(*find_ge_pid)(int, void *);
    void *(*alloc_pid)(void *, int *, size_t);
    void (*free_pid)(void *);
    void (*free_pids)(void **);
    void (*disable_pid_allocation)(void *);
    void (*attach_pid)(void *, unsigned int);
    void (*detach_pid)(void **, void *, unsigned int);
    void (*change_pid)(void **, void *, unsigned int, void *);
    void (*exchange_tids)(void *, void *);
    void (*transfer_pid)(void *, void *, unsigned int);
    void *(*find_task_by_pid_ns)(int, void *);
    void *(*find_task_by_vpid)(int);
    void *(*find_get_task_by_vpid)(int);
    void *(*pidfd_get_pid)(unsigned int, unsigned int *);
    void *(*pidfd_get_task)(int, unsigned int *);
    long (*sys_pidfd_open)(void *);
    int (*register_sysctls)(void *);
    void (*unregister_sysctls)(void *);
    void (*pid_idr_init)(void);
    long (*sys_pidfd_getfd)(void *);
};

static void reset_runtime_state(void)
{
    memset(init_task, 0, sizeof(init_task));
    memset(init_user_ns, 0, sizeof(init_user_ns));
    reset_fd_state();
    memset(remote_files, 0, sizeof(remote_files));
    remote_file_count = 0;
    cache_create_count = 0;
    cache_alloc_count = 0;
    cache_free_count = 0;
    last_cache_size = 0;
    last_cache_flags = 0;
    last_cache_align = 0;
    pidfs_prepare_count = 0;
    pidfs_add_count = 0;
    pidfs_remove_count = 0;
    pidfs_free_count = 0;
    pidfs_fail_once = 0;
    inject_idr_enomore_once = 0;
}

static void append_err_or_obj(const char *label, const void *ptr)
{
    if (is_err_ptr_value(ptr))
        reportf("%s=err%ld\n", label, ptr_err_value(ptr));
    else
        reportf("%s=%s\n", label, ptr_token(ptr));
}

static void append_pid_state(const char *label, void *pid, void *expect_ns)
{
    if (!pid || is_err_ptr_value(pid)) {
        append_err_or_obj(label, pid);
        return;
    }
    reportf("%s:count=%d:level=%d:nr=%d:nsmatch=%d:lists=%d%d%d%d\n",
            label, pid_count(pid), pid_level(pid),
            pid_nr_at(pid, (unsigned int)pid_level(pid)),
            pid_ns_at(pid, (unsigned int)pid_level(pid)) == expect_ns,
            pid_list_empty(pid, 0), pid_list_empty(pid, 1),
            pid_list_empty(pid, 2), pid_list_empty(pid, 3));
}

static void write_regs(void *regs, long di, long si, long dx)
{
    memset(regs, 0, 0x80);
    wr64(regs, OFF_REG_DI, (uint64_t)di);
    wr64(regs, OFF_REG_SI, (uint64_t)si);
    wr64(regs, OFF_REG_DX, (uint64_t)dx);
}

static void run_allocation_matrix(const struct impl_api *impl)
{
    void *ns = impl->ns;
    int tid;
    int tids2[2] = { 7, 8 };
    void *p1;
    void *p2;
    void *p3;
    void *ptmp;

    impl->pid_idr_init();
    reportf("init:pidmax=%u:allocated=%x:cache=%u/%x/%u:counts=%u/%u/%u\n",
            rd32(ns, OFF_NS_PID_MAX), rd32(ns, OFF_NS_PID_ALLOCATED),
            last_cache_size, last_cache_flags, last_cache_align,
            cache_create_count, cache_alloc_count, cache_free_count);

    p1 = impl->alloc_pid(ns, NULL, 0);
    append_pid_state("alloc-basic", p1, ns);
    reportf("basic:findsame=%d:nrns=%d:vnr=%d:ge1=%d\n",
            impl->find_pid_ns(pid_nr0(p1), ns) == p1,
            impl->pid_nr_ns(p1, ns), impl->pid_vnr(p1),
            impl->find_ge_pid(1, ns) == p1);

    p2 = impl->alloc_pid(ns, NULL, 0);
    append_pid_state("alloc-second", p2, ns);
    reportf("second:nr=%d:ge2=%d\n", pid_nr0(p2),
            impl->find_ge_pid(pid_nr0(p2), ns) == p2);

    tid = 42;
    p3 = impl->alloc_pid(ns, &tid, 1);
    append_pid_state("alloc-settid", p3, ns);
    ptmp = impl->alloc_pid(ns, &tid, 1);
    append_err_or_obj("alloc-settid-duplicate", ptmp);
    tid = 0;
    ptmp = impl->alloc_pid(ns, &tid, 1);
    append_err_or_obj("alloc-settid-zero", ptmp);
    ptmp = impl->alloc_pid(ns, tids2, 2);
    append_err_or_obj("alloc-settid-too-many", ptmp);

    inject_idr_enomore_once = 1;
    tid = 55;
    ptmp = impl->alloc_pid(ns, &tid, 1);
    append_pid_state("alloc-after-idr-retry", ptmp, ns);
    if (!is_err_ptr_value(ptmp) && ptmp)
        impl->free_pid(ptmp);

    pidfs_fail_once = 1;
    tid = 56;
    ptmp = impl->alloc_pid(ns, &tid, 1);
    append_err_or_obj("alloc-pidfs-fail", ptmp);

    impl->free_pid(p3);
    impl->free_pid(p2);
    impl->free_pid(p1);
    reportf("after-free:counts=%u/%u/%u:pidfs=%u/%u/%u/%u:idrhead=%d\n",
            cache_create_count, cache_alloc_count, cache_free_count,
            pidfs_prepare_count, pidfs_add_count, pidfs_remove_count,
            pidfs_free_count, rdptr(ns, OFF_NS_IDR + OFF_IDR_XA_HEAD) != NULL);

    impl->disable_pid_allocation(ns);
    reportf("disable:allocated=%x\n", rd32(ns, OFF_NS_PID_ALLOCATED));
    ptmp = impl->alloc_pid(ns, NULL, 0);
    append_err_or_obj("alloc-disabled", ptmp);
}

static void run_task_matrix(const struct impl_api *impl, void *current)
{
    void *ns = impl->ns;
    void *pa = impl->alloc_pid(ns, NULL, 0);
    void *pb = impl->alloc_pid(ns, NULL, 0);
    void *ta = new_task();
    void *tb = new_task();
    void *tc = new_task();
    void *sig_a = rdptr(ta, OFF_TASK_SIGNAL);
    void **pids_a = (void **)((unsigned char *)sig_a + OFF_SIGNAL_PIDS);
    void *got;
    unsigned int before_pa;
    unsigned int before_ta;

    require_true(!is_err_ptr_value(pa) && pa && !is_err_ptr_value(pb) && pb,
                 "task-matrix pid allocation");
    reportf("taskmatrix:nra=%d:nrb=%d\n", pid_nr0(pa), pid_nr0(pb));

    set_current_pid(ta, pa);
    set_current_pid(tb, pb);
    impl->attach_pid(ta, PIDTYPE_PID);
    impl->attach_pid(tb, PIDTYPE_PID);
    reportf("attach:pa_ta=%d:pb_tb=%d:empty=%d%d\n",
            impl->pid_task(pa, PIDTYPE_PID) == ta,
            impl->pid_task(pb, PIDTYPE_PID) == tb,
            pid_list_empty(pa, 1), pid_list_empty(pb, 1));

    before_pa = (unsigned int)pid_count(pa);
    got = impl->get_task_pid(ta, PIDTYPE_PID);
    reportf("gettaskpid:same=%d:delta=%d\n", got == pa,
            (unsigned int)pid_count(pa) - before_pa);
    before_ta = (unsigned int)task_usage(ta);
    got = impl->get_pid_task(pa, PIDTYPE_PID);
    reportf("getpidtask:same=%d:usage-delta=%d\n", got == ta,
            (unsigned int)task_usage(ta) - before_ta);

    set_current_pid(current, pa);
    got = impl->find_get_task_by_vpid(pid_nr0(pa));
    reportf("findgettask:same=%d:usage=%d\n", got == ta, task_usage(ta));
    got = impl->find_get_pid(pid_nr0(pa));
    reportf("findgetpid:same=%d:count=%d\n", got == pa, pid_count(pa));
    reportf("tasknr-pre:threadmatch=%d:directnr=%d:threadnr=%d\n",
            rdptr(ta, OFF_TASK_THREAD_PID) == pa,
            impl->pid_nr_ns(pa, ns),
            rdptr(ta, OFF_TASK_THREAD_PID) ? pid_nr0(rdptr(ta, OFF_TASK_THREAD_PID)) : -1);
    reportf("tasknr:pid=%d:tgid0=%d:active=%d\n",
            impl->task_pid_nr_ns(ta, PIDTYPE_PID, ns),
            impl->task_pid_nr_ns(ta, PIDTYPE_TGID, ns),
            impl->task_active_pid_ns(ta) == ns);

    impl->exchange_tids(ta, tb);
    reportf("exchange:a_thread=%d:b_thread=%d:a_num=%d:b_num=%d:pa_task_b=%d:pb_task_a=%d\n",
            rdptr(ta, OFF_TASK_THREAD_PID) == pb,
            rdptr(tb, OFF_TASK_THREAD_PID) == pa,
            (int)rd32(ta, OFF_TASK_PID_NUMBER) == pid_nr0(pb),
            (int)rd32(tb, OFF_TASK_PID_NUMBER) == pid_nr0(pa),
            impl->pid_task(pa, PIDTYPE_PID) == tb,
            impl->pid_task(pb, PIDTYPE_PID) == ta);

    /* Restore ownership before exercising signal-array change/transfer paths. */
    impl->exchange_tids(ta, tb);
    pids_a[PIDTYPE_TGID] = pa;
    wrptr(ta, OFF_TASK_THREAD_PID, pa);
    impl->attach_pid(ta, PIDTYPE_TGID);
    reportf("attach-tgid:same=%d\n", impl->pid_task(pa, PIDTYPE_TGID) == ta);
    impl->change_pid(pids_a, ta, PIDTYPE_TGID, pb);
    reportf("change-tgid:oldempty=%d:newsame=%d:slot=%d\n",
            impl->pid_task(pa, PIDTYPE_TGID) == NULL,
            impl->pid_task(pb, PIDTYPE_TGID) == ta,
            pids_a[PIDTYPE_TGID] == pb);

    set_current_pid(tc, pb);
    impl->transfer_pid(ta, tc, PIDTYPE_TGID);
    reportf("transfer-tgid:newsame=%d:oldlinkpoison=%lx\n",
            impl->pid_task(pb, PIDTYPE_TGID) == tc,
            (unsigned long)rd64(ta, OFF_TASK_PID_LINKS + PIDTYPE_TGID * 0x10UL + 8));

    /* detach_pid's public contract is exercised on the type-0 list after the
     * exchange restore.  The old pid remains live and can still be looked up. */
    impl->detach_pid((void **)((unsigned char *)sig_a + OFF_SIGNAL_PIDS), ta, PIDTYPE_PID);
    reportf("detach-pid:detached=%d:lookup=%d\n",
            impl->pid_task(pa, PIDTYPE_PID) != ta,
            impl->find_pid_ns(pid_nr0(pa), ns) == pa);
}

static void run_pidfd_matrix(const struct impl_api *impl, void *current)
{
    void *ns = impl->ns;
    void *pid = impl->alloc_pid(ns, NULL, 0);
    void *task = current;
    unsigned char regs[0x80];
    long fd;
    long result;
    unsigned int flags = 0xffffffffU;
    void *gotpid;
    void *gottask;

    require_true(!is_err_ptr_value(pid) && pid, "pidfd pid allocation");
    set_current_pid(task, pid);
    impl->attach_pid(task, PIDTYPE_PID);
    set_current_pid(current, pid);

    write_regs(regs, pid_nr0(pid), 0, 0);
    fd = impl->sys_pidfd_open(regs);
    reportf("pidfdopen:fd=%ld:install=%u\n", fd, fd_install_count);

    gotpid = impl->pidfd_get_pid((unsigned int)fd, &flags);
    reportf("pidfdgetpid:same=%d:flags=%x:count=%d\n", gotpid == pid, flags,
            pid_count(pid));
    impl->put_pid(gotpid);

    gottask = impl->pidfd_get_task((int)fd, &flags);
    reportf("pidfdgettask:same=%d:flags=%x:usage=%d\n", gottask == task, flags,
            task_usage(task));

    gottask = impl->pidfd_get_task(PIDFD_SELF_THREAD, &flags);
    reportf("pidfdself:same-current=%d:flags=%x\n", gottask == current, flags);
    gotpid = impl->pidfd_get_pid(63, &flags);
    append_err_or_obj("pidfdbadfd", gotpid);

    write_regs(regs, pid_nr0(pid), 0x800 | 0x80, 0);
    result = impl->sys_pidfd_open(regs);
    reportf("pidfdopen-validflags=%ld\n", result);
    write_regs(regs, pid_nr0(pid), 1, 0);
    result = impl->sys_pidfd_open(regs);
    reportf("pidfdopen-badflags=%ld\n", result);
    write_regs(regs, -1, 0, 0);
    result = impl->sys_pidfd_open(regs);
    reportf("pidfdopen-badpid=%ld\n", result);

    write_regs(regs, fd, REMOTE_FD_NUMBER, 0);
    result = impl->sys_pidfd_getfd(regs);
    reportf("pidfdgetfd:ret=%ld:receive=%u:fget=%u\n", result, receive_fd_count,
            fget_task_count);
    write_regs(regs, fd, REMOTE_FD_NUMBER, 1);
    result = impl->sys_pidfd_getfd(regs);
    reportf("pidfdgetfd-badflags=%ld\n", result);
    write_regs(regs, 63, REMOTE_FD_NUMBER, 0);
    result = impl->sys_pidfd_getfd(regs);
    reportf("pidfdgetfd-badfd=%ld\n", result);
    ptrace_allowed = false;
    write_regs(regs, fd, REMOTE_FD_NUMBER, 0);
    result = impl->sys_pidfd_getfd(regs);
    reportf("pidfdgetfd-ptrace-denied=%ld\n", result);
    ptrace_allowed = true;
    wr32(task, OFF_TASK_FLAGS, PF_EXITING);
    write_regs(regs, fd, REMOTE_FD_NUMBER, 0);
    result = impl->sys_pidfd_getfd(regs);
    reportf("pidfdgetfd-exiting=%ld\n", result);
    wr32(task, OFF_TASK_FLAGS, 0);
}

static void run_sysctl_surface(const struct impl_api *impl)
{
    reportf("sysctl:register=%d:unregister-returned=1\n",
            impl->register_sysctls(impl->ns));
    impl->unregister_sysctls(impl->ns);
}

static char *run_one(const struct impl_api *impl, char **out)
{
    void *current = new_task();
    char *copy;

    reset_runtime_state();
    reset_transcript();
    const_current_task = (uint64_t)(uintptr_t)current;
    set_current_pid(current, impl->initpid);

    reportf("impl=implementation\n");
    reportf("boot-objects:initpid-level=%d:initpid-ns=%d:initpid-count=%d\n",
            pid_level(impl->initpid), pid_ns_at(impl->initpid, 0) == impl->ns,
            pid_count(impl->initpid));
    run_sysctl_surface(impl);
    run_allocation_matrix(impl);

    /* Allocation matrix disables the boot namespace as its final edge case.
     * Restore the upstream ADDING bit in this host-only copy for independent
     * task/pidfd matrices; both implementations receive exactly the same state. */
    wr32(impl->ns, OFF_NS_PID_ALLOCATED,
         rd32(impl->ns, OFF_NS_PID_ALLOCATED) | PIDNS_ADDING);
    run_task_matrix(impl, current);
    run_pidfd_matrix(impl, current);
    reportf("preempt-final=%llu\n", (unsigned long long)__preempt_count);
    append_events();

    copy = malloc(report_len + 1);
    require_true(copy != NULL, "transcript allocation");
    memcpy(copy, report_buf, report_len + 1);
    *out = copy;
    return copy;
}

int main(void)
{
    struct impl_api oracle = {
        .name = "oracle",
        .ns = oracle_init_pid_ns,
        .initpid = oracle_init_struct_pid,
        .put_pid = oracle_put_pid,
        .find_pid_ns = oracle_find_pid_ns,
        .find_vpid = oracle_find_vpid,
        .pid_task = oracle_pid_task,
        .get_task_pid = oracle_get_task_pid,
        .get_pid_task = oracle_get_pid_task,
        .find_get_pid = oracle_find_get_pid,
        .pid_nr_ns = oracle_pid_nr_ns,
        .pid_vnr = oracle_pid_vnr,
        .task_pid_nr_ns = oracle___task_pid_nr_ns,
        .task_active_pid_ns = oracle_task_active_pid_ns,
        .find_ge_pid = oracle_find_ge_pid,
        .alloc_pid = oracle_alloc_pid,
        .free_pid = oracle_free_pid,
        .free_pids = oracle_free_pids,
        .disable_pid_allocation = oracle_disable_pid_allocation,
        .attach_pid = oracle_attach_pid,
        .detach_pid = oracle_detach_pid,
        .change_pid = oracle_change_pid,
        .exchange_tids = oracle_exchange_tids,
        .transfer_pid = oracle_transfer_pid,
        .find_task_by_pid_ns = oracle_find_task_by_pid_ns,
        .find_task_by_vpid = oracle_find_task_by_vpid,
        .find_get_task_by_vpid = oracle_find_get_task_by_vpid,
        .pidfd_get_pid = oracle_pidfd_get_pid,
        .pidfd_get_task = oracle_pidfd_get_task,
        .sys_pidfd_open = oracle___x64_sys_pidfd_open,
        .register_sysctls = oracle_register_pidns_sysctls,
        .unregister_sysctls = oracle_unregister_pidns_sysctls,
        .pid_idr_init = oracle_pid_idr_init,
        .sys_pidfd_getfd = oracle___x64_sys_pidfd_getfd,
    };
    struct impl_api rust = {
        .name = "rust",
        .ns = init_pid_ns,
        .initpid = init_struct_pid,
        .put_pid = put_pid,
        .find_pid_ns = find_pid_ns,
        .find_vpid = find_vpid,
        .pid_task = pid_task,
        .get_task_pid = get_task_pid,
        .get_pid_task = get_pid_task,
        .find_get_pid = find_get_pid,
        .pid_nr_ns = pid_nr_ns,
        .pid_vnr = pid_vnr,
        .task_pid_nr_ns = __task_pid_nr_ns,
        .task_active_pid_ns = task_active_pid_ns,
        .find_ge_pid = find_ge_pid,
        .alloc_pid = alloc_pid,
        .free_pid = free_pid,
        .free_pids = free_pids,
        .disable_pid_allocation = disable_pid_allocation,
        .attach_pid = attach_pid,
        .detach_pid = detach_pid,
        .change_pid = change_pid,
        .exchange_tids = exchange_tids,
        .transfer_pid = transfer_pid,
        .find_task_by_pid_ns = find_task_by_pid_ns,
        .find_task_by_vpid = find_task_by_vpid,
        .find_get_task_by_vpid = find_get_task_by_vpid,
        .pidfd_get_pid = pidfd_get_pid,
        .pidfd_get_task = pidfd_get_task,
        .sys_pidfd_open = __x64_sys_pidfd_open,
        .register_sysctls = register_pidns_sysctls,
        .unregister_sysctls = unregister_pidns_sysctls,
        .pid_idr_init = pid_idr_init,
        .sys_pidfd_getfd = __x64_sys_pidfd_getfd,
    };
    char *oracle_report = NULL;
    char *rust_report = NULL;
    bool same;

    run_one(&oracle, &oracle_report);
    run_one(&rust, &rust_report);
    same = strcmp(oracle_report, rust_report) == 0;
    printf("pid differential transcript comparison: %s\n", same ? "MATCH" : "MISMATCH");
    printf("oracle-bytes=%zu rust-bytes=%zu checks=%u\n",
           strlen(oracle_report), strlen(rust_report), checks);
    if (!same) {
        FILE *f = fopen("/tmp/pid-oracle-report.txt", "w");
        if (f) {
            fputs(oracle_report, f);
            fclose(f);
        }
        f = fopen("/tmp/pid-rust-report.txt", "w");
        if (f) {
            fputs(rust_report, f);
            fclose(f);
        }
        fprintf(stderr, "transcripts written to /tmp/pid-{oracle,rust}-report.txt\n");
        free(oracle_report);
        free(rust_report);
        return 1;
    }
    puts("pid lifecycle/task-list/pidfd differential: failures=0");
    free(oracle_report);
    free(rust_report);
    return 0;
}
