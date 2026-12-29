#define _GNU_SOURCE

#include <sys/types.h>
#include <sys/wait.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/time.h>
#include <sys/resource.h>
#include <sys/poll.h>
#include <sys/sysinfo.h>
#include <sys/syscall.h>
#include <linux/futex.h>
#include <sched.h>
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <signal.h>
#include <stdarg.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <dirent.h>

#define ARRAY_SIZE(x) (sizeof(x) / sizeof((x)[0]))
#define STRESS_VERSION "2026-12-29.2"

static void write_stdout_atomic(const char *buf, size_t len)
{
    while (len != 0) {
        ssize_t ret = write(STDOUT_FILENO, buf, len);

        if (ret < 0) {
            if (errno == EINTR)
                continue;
            return;
        }
        buf += ret;
        len -= (size_t)ret;
    }
}

/* Serial-output writes are the machine-readable contract of this harness.
 * Build each verdict in memory and issue one write(2).  In particular,
 * unbuffered stdio is not sufficient: it may emit a character at a time and
 * unrelated processes can then interleave verdict lines. */
static void output_line(const char *tag, const char *test, const char *fmt, va_list ap)
{
    char buf[1024];
    int used;
    int added;
    size_t len;

    used = snprintf(buf, sizeof(buf), "%s %s", tag, test);
    if (used < 0)
        return;
    if ((size_t)used >= sizeof(buf))
        used = (int)sizeof(buf) - 2;
    if (fmt != NULL) {
        added = snprintf(buf + used, sizeof(buf) - (size_t)used, " ");
        if (added > 0)
            used += added < (int)(sizeof(buf) - (size_t)used) ? added : (int)(sizeof(buf) - (size_t)used) - 1;
        if ((size_t)used < sizeof(buf) - 2) {
            added = vsnprintf(buf + used, sizeof(buf) - (size_t)used, fmt, ap);
            if (added > 0)
                used += added < (int)(sizeof(buf) - (size_t)used) ? added : (int)(sizeof(buf) - (size_t)used) - 1;
        }
    }
    if ((size_t)used >= sizeof(buf))
        used = (int)sizeof(buf) - 2;
    buf[used++] = '\n';
    len = (size_t)used;
    write_stdout_atomic(buf, len);
}

static int stress_fail(const char *test, const char *reason, const char *fmt, ...)
{
    char reasoned[256];
    va_list ap;

    snprintf(reasoned, sizeof(reasoned), "%s reason=%s", test, reason);
    va_start(ap, fmt);
    output_line("STRESS_FAIL", reasoned, fmt, ap);
    va_end(ap);
    return 1;
}

static void stress_pass(const char *test, const char *fmt, ...)
{
    va_list ap;

    va_start(ap, fmt);
    output_line("STRESS_PASS", test, fmt, ap);
    va_end(ap);
}

static void stress_info(const char *test, const char *fmt, ...)
{
    va_list ap;

    va_start(ap, fmt);
    output_line("STRESS_INFO", test, fmt, ap);
    va_end(ap);
}

static void stress_skip(const char *test, const char *fmt, ...)
{
    va_list ap;

    va_start(ap, fmt);
    output_line("STRESS_SKIP", test, fmt, ap);
    va_end(ap);
}

static uint64_t now_ms(void)
{
    struct timespec ts;

    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000 + (uint64_t)ts.tv_nsec / 1000000;
}

static uint64_t xorshift64(uint64_t *state)
{
    uint64_t x = *state;

    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    return x;
}

static uint8_t pattern_byte(uint64_t pos, uint64_t salt)
{
    uint64_t x = pos + salt * UINT64_C(0x9e3779b97f4a7c15);

    x ^= x >> 29;
    x *= UINT64_C(0xbf58476d1ce4e5b9);
    x ^= x >> 32;
    return (uint8_t)x;
}

static uint64_t fnv1a64_update(uint64_t hash, const void *data, size_t len)
{
    const unsigned char *p = data;
    size_t i;

    for (i = 0; i < len; i++) {
        hash ^= p[i];
        hash *= UINT64_C(1099511628211);
    }
    return hash;
}

static uint64_t pattern_hash(uint64_t len, uint64_t salt)
{
    uint64_t hash = UINT64_C(1469598103934665603);
    uint64_t pos;

    for (pos = 0; pos < len; pos++) {
        hash ^= pattern_byte(pos, salt);
        hash *= UINT64_C(1099511628211);
    }
    return hash;
}

static int write_all(int fd, const void *data, size_t len)
{
    const unsigned char *p = data;

    while (len != 0) {
        ssize_t ret = write(fd, p, len);

        if (ret < 0) {
            if (errno == EINTR)
                continue;
            return -1;
        }
        if (ret == 0) {
            errno = EIO;
            return -1;
        }
        p += ret;
        len -= (size_t)ret;
    }
    return 0;
}

static int read_exact_timeout(int fd, void *data, size_t len, int timeout_ms)
{
    unsigned char *p = data;

    while (len != 0) {
        struct pollfd pfd = { .fd = fd, .events = POLLIN };
        int pret = poll(&pfd, 1, timeout_ms);
        ssize_t ret;

        if (pret == 0) {
            errno = ETIMEDOUT;
            return -1;
        }
        if (pret < 0) {
            if (errno == EINTR)
                continue;
            return -1;
        }
        ret = read(fd, p, len);
        if (ret < 0) {
            if (errno == EINTR)
                continue;
            return -1;
        }
        if (ret == 0) {
            errno = EPIPE;
            return -1;
        }
        p += ret;
        len -= (size_t)ret;
    }
    return 0;
}

static int wait_for_child(const char *test, pid_t pid, int expected_status)
{
    int status;
    pid_t ret;

    do {
        ret = waitpid(pid, &status, 0);
    } while (ret < 0 && errno == EINTR);
    if (ret < 0)
        return stress_fail(test, "waitpid_failed", "errno=%d", errno);
    if (!WIFEXITED(status))
        return stress_fail(test, "child_not_exited", "status=0x%x", status);
    if (WEXITSTATUS(status) != expected_status)
        return stress_fail(test, "child_status", "got=%d expected=%d",
                           WEXITSTATUS(status), expected_status);
    return 0;
}

static long read_memtotal_kb(void)
{
    FILE *f = fopen("/proc/meminfo", "r");
    char key[64];
    long value;
    char unit[32];

    if (f != NULL) {
        while (fscanf(f, "%63s %ld %31s", key, &value, unit) == 3) {
            if (strcmp(key, "MemTotal:") == 0) {
                fclose(f);
                return value;
            }
        }
        fclose(f);
    }
    /* The validation kernel's minimal config may omit procfs.  sysinfo(2)
     * is the kernel syscall source for the same total-memory fact and keeps
     * memory-pressure sizing independent of the optional procfs battery. */
    {
        struct sysinfo info;
        uint64_t bytes;

        if (sysinfo(&info) != 0)
            return -1;
        bytes = (uint64_t)info.totalram * (uint64_t)info.mem_unit;
        return bytes > UINT64_C(9223372036854775807) ? -1 : (long)(bytes / 1024);
    }
}

static int read_key_file(const char *path, size_t *bytes_out)
{
    char buf[2048];
    ssize_t ret;
    int fd = open(path, O_RDONLY | O_CLOEXEC);
    size_t total = 0;

    if (fd < 0)
        return -1;
    for (;;) {
        ret = read(fd, buf, sizeof(buf));
        if (ret < 0) {
            if (errno == EINTR)
                continue;
            close(fd);
            return -1;
        }
        if (ret == 0)
            break;
        total += (size_t)ret;
        if (total >= 16384) {
            /* The stress object is repeated open/read/close behavior, not
             * consumption of unbounded proc output. */
            break;
        }
    }
    close(fd);
    if (bytes_out != NULL)
        *bytes_out = total;
    return total == 0 ? -1 : 0;
}

static int cmd_cpureport(void)
{
    cpu_set_t set;
    int affinity_count = 0;
    long sysconf_count;
    char online[128] = "unavailable";
    int fd;
    ssize_t ret;

    if (sched_getaffinity(0, sizeof(set), &set) == 0)
        affinity_count = CPU_COUNT(&set);
    sysconf_count = sysconf(_SC_NPROCESSORS_ONLN);
    fd = open("/sys/devices/system/cpu/online", O_RDONLY | O_CLOEXEC);
    if (fd >= 0) {
        ret = read(fd, online, sizeof(online) - 1);
        close(fd);
        if (ret > 0) {
            online[ret] = '\0';
            online[strcspn(online, "\n")] = '\0';
        } else {
            strcpy(online, "empty");
        }
    }
    stress_pass("cpureport", "affinity_cpus=%d sysconf_cpus=%ld sysfs_online=%s",
                affinity_count, sysconf_count, online);
    return affinity_count >= 1 && sysconf_count >= 1 ? 0 : 1;
}

static int cmd_forkexec(int rounds, int width)
{
    uint64_t start = now_ms();
    uint64_t children = 0;
    uint64_t execs = 0;
    int round;

    for (round = 0; round < rounds; round++) {
        pid_t pids[8];
        int expected[8];
        int lane;
        int launched = 0;

        if (width > (int)ARRAY_SIZE(pids))
            return stress_fail("forkexec", "width_too_large", "width=%d", width);
        for (lane = 0; lane < width; lane++) {
            int do_exec = ((round + lane) & 1) == 0;
            pid_t pid = fork();

            if (pid < 0) {
                int saved = errno;
                int i;

                for (i = 0; i < launched; i++)
                    waitpid(pids[i], NULL, 0);
                return stress_fail("forkexec", "fork_failed", "round=%d errno=%d", round, saved);
            }
            if (pid == 0) {
                if (do_exec) {
                    execl("/bin/busybox", "busybox", "true", (char *)NULL);
                    _exit(120);
                }
                _exit((round + lane) % 31);
            }
            pids[launched] = pid;
            expected[launched] = do_exec ? 0 : (round + lane) % 31;
            launched++;
            children++;
            execs += do_exec;
        }
        for (lane = 0; lane < launched; lane++) {
            if (wait_for_child("forkexec", pids[lane], expected[lane]) != 0)
                return 1;
        }
    }
    stress_pass("forkexec", "rounds=%d width=%d children=%llu execs=%llu elapsed_ms=%llu",
                rounds, width, (unsigned long long)children,
                (unsigned long long)execs, (unsigned long long)(now_ms() - start));
    return 0;
}

static void fill_mapping_sample(unsigned char *p, size_t len, uint64_t seed)
{
    size_t page = (size_t)sysconf(_SC_PAGESIZE);
    size_t off;

    for (off = 0; off < len; off += page)
        p[off] = pattern_byte(seed + off, 17);
    if (len > 1)
        p[len - 1] = pattern_byte(seed + len - 1, 17);
    if (len > page / 2)
        p[page / 2] = pattern_byte(seed + page / 2, 17);
}

static int verify_mapping_sample(const unsigned char *p, size_t len, uint64_t seed)
{
    size_t page = (size_t)sysconf(_SC_PAGESIZE);
    size_t off;

    for (off = 0; off < len; off += page) {
        if (p[off] != pattern_byte(seed + off, 17))
            return -1;
    }
    if (len > 1 && p[len - 1] != pattern_byte(seed + len - 1, 17))
        return -1;
    if (len > page / 2 && p[page / 2] != pattern_byte(seed + page / 2, 17))
        return -1;
    return 0;
}

static int cmd_mmapchurn(int iterations)
{
    uint64_t rnd = UINT64_C(0x78d3a19c245bb01f);
    uint64_t start = now_ms();
    uint64_t bytes = 0;
    uint64_t remaps = 0;
    long page_long = sysconf(_SC_PAGESIZE);
    size_t page = (size_t)page_long;
    int i;

    for (i = 0; i < iterations; i++) {
        size_t pages = 1 + (size_t)(xorshift64(&rnd) % 32);
        size_t len = pages * page;
        uint64_t seed = xorshift64(&rnd);
        unsigned char *p = mmap(NULL, len, PROT_READ | PROT_WRITE,
                                MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);

        if (p == MAP_FAILED)
            return stress_fail("mmapchurn", "mmap_failed", "iter=%d errno=%d", i, errno);
        fill_mapping_sample(p, len, seed);
        if ((i % 5) == 0 && mprotect(p, len, PROT_READ) != 0) {
            int saved = errno;
            munmap(p, len);
            return stress_fail("mmapchurn", "mprotect_failed", "iter=%d errno=%d", i, saved);
        }
        if (verify_mapping_sample(p, len, seed) != 0) {
            munmap(p, len);
            return stress_fail("mmapchurn", "data_mismatch", "iter=%d len=%zu", i, len);
        }
        if ((i % 11) == 0 && len < page * 16) {
            size_t new_len = len * 2;
            unsigned char *q = mremap(p, len, new_len, MREMAP_MAYMOVE);

            if (q == MAP_FAILED) {
                int saved = errno;
                munmap(p, len);
                return stress_fail("mmapchurn", "mremap_failed", "iter=%d errno=%d", i, saved);
            }
            p = q;
            if (verify_mapping_sample(p, len, seed) != 0) {
                munmap(p, new_len);
                return stress_fail("mmapchurn", "mremap_data_mismatch", "iter=%d", i);
            }
            len = new_len;
            remaps++;
        }
        if (munmap(p, len) != 0)
            return stress_fail("mmapchurn", "munmap_failed", "iter=%d errno=%d", i, errno);
        bytes += len;
    }
    stress_pass("mmapchurn", "iterations=%d bytes=%llu remaps=%llu elapsed_ms=%llu",
                iterations, (unsigned long long)bytes, (unsigned long long)remaps,
                (unsigned long long)(now_ms() - start));
    return 0;
}

static int pipe_one_round(int round, size_t total)
{
    int fds[2];
    pid_t pid;
    size_t pos = 0;
    unsigned char buf[8192];

    if (pipe(fds) != 0)
        return -errno;
    pid = fork();
    if (pid < 0) {
        int saved = errno;
        close(fds[0]);
        close(fds[1]);
        return -saved;
    }
    if (pid == 0) {
        size_t rpos = 0;
        unsigned char rbuf[8192];

        close(fds[1]);
        for (;;) {
            ssize_t ret = read(fds[0], rbuf, sizeof(rbuf));
            ssize_t i;

            if (ret < 0) {
                if (errno == EINTR)
                    continue;
                _exit(21);
            }
            if (ret == 0)
                break;
            for (i = 0; i < ret; i++) {
                if (rbuf[i] != pattern_byte((uint64_t)rpos + (uint64_t)i, (uint64_t)round + 3))
                    _exit(22);
            }
            rpos += (size_t)ret;
        }
        close(fds[0]);
        _exit(rpos == total ? 0 : 23);
    }
    close(fds[0]);
    while (pos < total) {
        size_t chunk = 1024 + (size_t)((pos / 1024 + (size_t)round) % 7) * 512;
        size_t i;

        if (chunk > sizeof(buf))
            chunk = sizeof(buf);
        if (chunk > total - pos)
            chunk = total - pos;
        for (i = 0; i < chunk; i++)
            buf[i] = pattern_byte((uint64_t)pos + (uint64_t)i, (uint64_t)round + 3);
        if (write_all(fds[1], buf, chunk) != 0) {
            int saved = errno;
            close(fds[1]);
            waitpid(pid, NULL, 0);
            return -saved;
        }
        pos += chunk;
    }
    close(fds[1]);
    {
        int status;
        pid_t ret;

        do {
            ret = waitpid(pid, &status, 0);
        } while (ret < 0 && errno == EINTR);
        if (ret < 0)
            return -errno;
        if (!WIFEXITED(status) || WEXITSTATUS(status) != 0)
            return status == 0 ? -EIO : -(1000 + (WIFEXITED(status) ? WEXITSTATUS(status) : 0));
    }
    return 0;
}

static int cmd_pipeping(int rounds, size_t bytes_per_round)
{
    uint64_t start = now_ms();
    uint64_t total = 0;
    int round;

    for (round = 0; round < rounds; round++) {
        int ret = pipe_one_round(round, bytes_per_round);

        if (ret != 0)
            return stress_fail("pipeping", "round_failed", "round=%d detail=%d", round, ret);
        total += bytes_per_round;
    }
    stress_pass("pipeping", "rounds=%d bytes=%llu elapsed_ms=%llu",
                rounds, (unsigned long long)total,
                (unsigned long long)(now_ms() - start));
    return 0;
}

static volatile sig_atomic_t signal_got_usr1;
static volatile sig_atomic_t signal_got_usr2;
static int signal_ack_fd = -1;

static void signalping_handler(int sig)
{
    if (sig == SIGUSR1) {
        char byte = 'A';

        signal_got_usr1++;
        if (signal_ack_fd >= 0)
            (void)write(signal_ack_fd, &byte, 1);
    } else if (sig == SIGUSR2) {
        signal_got_usr2 = 1;
    }
}

static int cmd_signalping(int rounds)
{
    int ready_pipe[2];
    int ack_pipe[2];
    pid_t pid;
    int i;
    uint64_t start = now_ms();

    if (pipe(ready_pipe) != 0 || pipe(ack_pipe) != 0)
        return stress_fail("signalping", "pipe_failed", "errno=%d", errno);
    pid = fork();
    if (pid < 0)
        return stress_fail("signalping", "fork_failed", "errno=%d", errno);
    if (pid == 0) {
        struct sigaction sa;
        char ready = 'R';

        close(ready_pipe[0]);
        close(ack_pipe[0]);
        memset(&sa, 0, sizeof(sa));
        sa.sa_handler = signalping_handler;
        sigemptyset(&sa.sa_mask);
        if (sigaction(SIGUSR1, &sa, NULL) != 0 || sigaction(SIGUSR2, &sa, NULL) != 0)
            _exit(31);
        signal_ack_fd = ack_pipe[1];
        if (write_all(ready_pipe[1], &ready, 1) != 0)
            _exit(32);
        while (!signal_got_usr2)
            pause();
        _exit(signal_got_usr1 == rounds ? 0 : 33);
    }
    close(ready_pipe[1]);
    close(ack_pipe[1]);
    {
        char ready;

        if (read_exact_timeout(ready_pipe[0], &ready, 1, 3000) != 0 || ready != 'R') {
            kill(pid, SIGKILL);
            waitpid(pid, NULL, 0);
            return stress_fail("signalping", "ready_timeout", "errno=%d", errno);
        }
    }
    close(ready_pipe[0]);
    for (i = 0; i < rounds; i++) {
        char ack;

        if (kill(pid, SIGUSR1) != 0) {
            int saved = errno;
            kill(pid, SIGKILL);
            waitpid(pid, NULL, 0);
            return stress_fail("signalping", "kill_failed", "iter=%d errno=%d", i, saved);
        }
        if (read_exact_timeout(ack_pipe[0], &ack, 1, 3000) != 0 || ack != 'A') {
            int saved = errno;
            kill(pid, SIGKILL);
            waitpid(pid, NULL, 0);
            return stress_fail("signalping", "ack_timeout", "iter=%d errno=%d", i, saved);
        }
    }
    close(ack_pipe[0]);
    if (kill(pid, SIGUSR2) != 0)
        return stress_fail("signalping", "stop_signal_failed", "errno=%d", errno);
    if (wait_for_child("signalping", pid, 0) != 0)
        return 1;
    stress_pass("signalping", "rounds=%d elapsed_ms=%llu",
                rounds, (unsigned long long)(now_ms() - start));
    return 0;
}

static int raw_clock_nanosleep(clockid_t clock, int flags,
                               const struct timespec *req, struct timespec *remain)
{
    long ret = syscall(SYS_clock_nanosleep, clock, flags, req, remain);

    /* syscall(2) is the generic libc system-call trapdoor: it invokes the
     * requested table entry directly but normalizes errors to -1/errno.
     * Return the positive errno number so checks match clock_nanosleep's
     * conventional direct-error reporting while bypassing its libc wrapper. */
    if (ret == -1)
        return errno;
    return (int)ret;
}

static int cmd_clocknanosleep(void)
{
    struct timespec req = { .tv_sec = 0, .tv_nsec = 1000000 };
    struct timespec bad_nsec = { .tv_sec = 0, .tv_nsec = 1000000000L };
    struct timespec abstime;
    uint64_t start;
    uint64_t elapsed;
    int ret;

    /* Positive relative sleep: this is the minimal regression probe for the
     * x86-64 pt_regs argument-order defect found in posix-stubs. */
    ret = raw_clock_nanosleep(CLOCK_MONOTONIC, 0, &req, NULL);
    if (ret != 0)
        return stress_fail("clocknanosleep", "relative_syscall_error", "error=%d", ret);

    /* Negative and boundary cases use the same normalized positive-errno
     * convention as the raw helper above.  They verify that argument decoding
     * reaches the intended validation logic rather than merely succeeding for
     * one pointer layout. */
    ret = raw_clock_nanosleep(CLOCK_MONOTONIC, 0, NULL, NULL);
    if (ret != EFAULT)
        return stress_fail("clocknanosleep", "null_request_error", "error=%d expected=%d", ret, EFAULT);

    ret = raw_clock_nanosleep(CLOCK_MONOTONIC, 0, &bad_nsec, NULL);
    if (ret != EINVAL)
        return stress_fail("clocknanosleep", "bad_nsec_error", "error=%d expected=%d", ret, EINVAL);

    ret = raw_clock_nanosleep(CLOCK_PROCESS_CPUTIME_ID, 0, &req, NULL);
    if (ret != EINVAL)
        return stress_fail("clocknanosleep", "unsupported_clock_error", "error=%d expected=%d", ret, EINVAL);

    /* TIMER_ABSTIME exercises the flags argument specifically.  A short
     * absolute deadline in the near future must be able to expire; use a
     * generous upper bound because this validation kernel has HZ=250 and no
     * high-resolution timers. */
    if (clock_gettime(CLOCK_MONOTONIC, &abstime) != 0)
        return stress_fail("clocknanosleep", "clock_gettime_failed", "errno=%d", errno);
    abstime.tv_nsec += 2000000L;
    if (abstime.tv_nsec >= 1000000000L) {
        abstime.tv_sec++;
        abstime.tv_nsec -= 1000000000L;
    }
    start = now_ms();
    ret = raw_clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &abstime, NULL);
    elapsed = now_ms() - start;
    if (ret != 0)
        return stress_fail("clocknanosleep", "abstime_syscall_error", "error=%d", ret);
    if (elapsed > 1000)
        return stress_fail("clocknanosleep", "abstime_duration_error", "elapsed_ms=%llu",
                           (unsigned long long)elapsed);

    /* An already-expired absolute deadline must return immediately. */
    if (clock_gettime(CLOCK_MONOTONIC, &abstime) != 0)
        return stress_fail("clocknanosleep", "clock_gettime_failed", "errno=%d", errno);
    abstime.tv_sec -= 1;
    start = now_ms();
    ret = raw_clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &abstime, NULL);
    elapsed = now_ms() - start;
    if (ret != 0)
        return stress_fail("clocknanosleep", "expired_abstime_error", "error=%d", ret);
    if (elapsed > 250)
        return stress_fail("clocknanosleep", "expired_abstime_duration", "elapsed_ms=%llu",
                           (unsigned long long)elapsed);

    stress_pass("clocknanosleep", "syscall=raw clock=CLOCK_MONOTONIC sleep_ns=1000000 negative_cases=3 abstime=pass expired_abstime=pass");
    return 0;
}

static int cmd_timerchurn(int iterations, long sleep_ns)
{
    uint64_t expected = (uint64_t)iterations * (uint64_t)sleep_ns;
    uint64_t total = 0;
    uint64_t max_one = 0;
    int i;
    uint64_t start = now_ms();

    for (i = 0; i < iterations; i++) {
        struct timespec before;
        struct timespec after;
        struct timespec req = {
            .tv_sec = sleep_ns / 1000000000L,
            .tv_nsec = sleep_ns % 1000000000L,
        };
        uint64_t delta;
        int ret;

        clock_gettime(CLOCK_MONOTONIC, &before);
        do {
            ret = syscall(SYS_nanosleep, &req, NULL);
        } while (ret < 0 && errno == EINTR);
        if (ret != 0)
            return stress_fail("timerchurn", "nanosleep_failed", "iter=%d errno=%d", i, errno);
        clock_gettime(CLOCK_MONOTONIC, &after);
        if (after.tv_sec < before.tv_sec ||
            (after.tv_sec == before.tv_sec && after.tv_nsec < before.tv_nsec))
            return stress_fail("timerchurn", "time_went_backward", "iter=%d", i);
        delta = (uint64_t)(after.tv_sec - before.tv_sec) * 1000000000ULL +
                (uint64_t)(after.tv_nsec - before.tv_nsec);
        total += delta;
        if (delta > max_one)
            max_one = delta;
        if ((i % 7) == 0)
            sched_yield();
    }
    if (total + expected / 10 < expected)
        return stress_fail("timerchurn", "undersleep", "total_ns=%llu expected_ns=%llu",
                           (unsigned long long)total, (unsigned long long)expected);
    if (total > expected * 30 + UINT64_C(2000000000))
        return stress_fail("timerchurn", "oversleep", "total_ns=%llu expected_ns=%llu",
                           (unsigned long long)total, (unsigned long long)expected);
    stress_pass("timerchurn", "iterations=%d requested_ns=%ld total_ns=%llu max_ns=%llu elapsed_ms=%llu",
                iterations, sleep_ns, (unsigned long long)total,
                (unsigned long long)max_one, (unsigned long long)(now_ms() - start));
    return 0;
}

static int write_pattern_file(int fd, uint64_t len, uint64_t salt, uint64_t *hash_out)
{
    unsigned char buf[8192];
    uint64_t pos = 0;
    uint64_t hash = UINT64_C(1469598103934665603);

    while (pos < len) {
        size_t chunk = sizeof(buf);
        size_t i;

        if ((uint64_t)chunk > len - pos)
            chunk = (size_t)(len - pos);
        for (i = 0; i < chunk; i++)
            buf[i] = pattern_byte(pos + i, salt);
        if (write_all(fd, buf, chunk) != 0)
            return -1;
        hash = fnv1a64_update(hash, buf, chunk);
        pos += chunk;
    }
    *hash_out = hash;
    return 0;
}

static int verify_pattern_file(const char *path, uint64_t expected_len, uint64_t salt,
                               uint64_t expected_hash)
{
    unsigned char buf[8192];
    uint64_t pos = 0;
    uint64_t hash = UINT64_C(1469598103934665603);
    struct stat st;
    int fd = open(path, O_RDONLY | O_CLOEXEC);

    if (fd < 0)
        return -1;
    if (fstat(fd, &st) != 0 || (uint64_t)st.st_size != expected_len) {
        close(fd);
        return -2;
    }
    for (;;) {
        ssize_t ret = read(fd, buf, sizeof(buf));
        ssize_t i;

        if (ret < 0) {
            if (errno == EINTR)
                continue;
            close(fd);
            return -3;
        }
        if (ret == 0)
            break;
        for (i = 0; i < ret; i++) {
            if (buf[i] != pattern_byte(pos + (uint64_t)i, salt)) {
                close(fd);
                return -4;
            }
        }
        hash = fnv1a64_update(hash, buf, (size_t)ret);
        pos += (uint64_t)ret;
    }
    close(fd);
    if (pos != expected_len)
        return -5;
    if (hash != expected_hash || hash != pattern_hash(expected_len, salt))
        return -6;
    return 0;
}

static int verify_sparse_file(const char *path)
{
    unsigned char buf[4096];
    size_t i;
    int fd = open(path, O_RDONLY | O_CLOEXEC);
    struct stat st;

    if (fd < 0)
        return -1;
    if (fstat(fd, &st) != 0 || st.st_size != 1024 * 1024) {
        close(fd);
        return -2;
    }
    if (lseek(fd, 128 * 1024, SEEK_SET) < 0) {
        close(fd);
        return -3;
    }
    if (read(fd, buf, sizeof(buf)) != (ssize_t)sizeof(buf)) {
        close(fd);
        return -4;
    }
    for (i = 0; i < sizeof(buf); i++) {
        if (buf[i] != 0) {
            close(fd);
            return -5;
        }
    }
    if (lseek(fd, 0, SEEK_SET) < 0 || read(fd, buf, sizeof(buf)) != (ssize_t)sizeof(buf)) {
        close(fd);
        return -6;
    }
    for (i = 0; i < sizeof(buf); i++) {
        if (buf[i] != pattern_byte(i, 99)) {
            close(fd);
            return -7;
        }
    }
    if (lseek(fd, 1024 * 1024 - 4096, SEEK_SET) < 0 ||
        read(fd, buf, sizeof(buf)) != (ssize_t)sizeof(buf)) {
        close(fd);
        return -8;
    }
    for (i = 0; i < sizeof(buf); i++) {
        if (buf[i] != pattern_byte(i, 100)) {
            close(fd);
            return -9;
        }
    }
    close(fd);
    return 0;
}

static int cmd_tmpfsio(int files)
{
    char dir[128];
    uint64_t rnd = UINT64_C(0x5d134a6f91db27d3) ^ (uint64_t)getpid();
    uint64_t start = now_ms();
    uint64_t bytes = 0;
    int created = 0;
    int i;

    snprintf(dir, sizeof(dir), "/tmp/stressfs.%ld", (long)getpid());
    if (mkdir(dir, 0700) != 0)
        return stress_fail("tmpfsio", "mkdir_failed", "errno=%d", errno);
    for (i = 0; i < files; i++) {
        char path[192];
        char renamed[192];
        uint64_t len = 4096 + xorshift64(&rnd) % (56 * 1024);
        uint64_t salt = xorshift64(&rnd);
        uint64_t hash = 0;
        int fd;
        int ret;

        snprintf(path, sizeof(path), "%s/file.%d", dir, i);
        snprintf(renamed, sizeof(renamed), "%s/file.%d.renamed", dir, i);
        fd = open(path, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0600);
        if (fd < 0) {
            stress_fail("tmpfsio", "create_failed", "iter=%d errno=%d", i, errno);
            goto fail;
        }
        if (write_pattern_file(fd, len, salt, &hash) != 0) {
            int saved = errno;
            close(fd);
            stress_fail("tmpfsio", "write_failed", "iter=%d errno=%d", i, saved);
            goto fail;
        }
        if (fsync(fd) != 0) {
            int saved = errno;
            close(fd);
            stress_fail("tmpfsio", "fsync_failed", "iter=%d errno=%d", i, saved);
            goto fail;
        }
        close(fd);
        if (rename(path, renamed) != 0) {
            stress_fail("tmpfsio", "rename_failed", "iter=%d errno=%d", i, errno);
            goto fail;
        }
        ret = verify_pattern_file(renamed, len, salt, hash);
        if (ret != 0) {
            stress_fail("tmpfsio", "verify_failed", "iter=%d detail=%d", i, ret);
            goto fail;
        }
        if (unlink(renamed) != 0) {
            stress_fail("tmpfsio", "unlink_failed", "iter=%d errno=%d", i, errno);
            goto fail;
        }
        bytes += len;
        created++;
    }
    for (i = 0; i < 160; i++) {
        char path[192];
        int fd;

        snprintf(path, sizeof(path), "%s/empty.%d", dir, i);
        fd = open(path, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0600);
        if (fd < 0) {
            stress_fail("tmpfsio", "empty_create_failed", "iter=%d errno=%d", i, errno);
            goto fail;
        }
        close(fd);
        if (unlink(path) != 0) {
            stress_fail("tmpfsio", "empty_unlink_failed", "iter=%d errno=%d", i, errno);
            goto fail;
        }
    }
    {
        char path[192];
        unsigned char buf[4096];
        int fd;
        size_t j;
        int ret;

        snprintf(path, sizeof(path), "%s/sparse", dir);
        fd = open(path, O_RDWR | O_CREAT | O_EXCL | O_CLOEXEC, 0600);
        if (fd < 0) {
            stress_fail("tmpfsio", "sparse_create_failed", "errno=%d", errno);
            goto fail;
        }
        if (ftruncate(fd, 1024 * 1024) != 0) {
            close(fd);
            stress_fail("tmpfsio", "sparse_truncate_failed", "errno=%d", errno);
            goto fail;
        }
        for (j = 0; j < sizeof(buf); j++)
            buf[j] = pattern_byte(j, 99);
        if (pwrite(fd, buf, sizeof(buf), 0) != (ssize_t)sizeof(buf)) {
            close(fd);
            stress_fail("tmpfsio", "sparse_head_write_failed", "errno=%d", errno);
            goto fail;
        }
        for (j = 0; j < sizeof(buf); j++)
            buf[j] = pattern_byte(j, 100);
        if (pwrite(fd, buf, sizeof(buf), 1024 * 1024 - 4096) != (ssize_t)sizeof(buf)) {
            close(fd);
            stress_fail("tmpfsio", "sparse_tail_write_failed", "errno=%d", errno);
            goto fail;
        }
        close(fd);
        ret = verify_sparse_file(path);
        if (ret != 0) {
            stress_fail("tmpfsio", "sparse_verify_failed", "detail=%d", ret);
            goto fail;
        }
        unlink(path);
    }
    if (rmdir(dir) != 0)
        return stress_fail("tmpfsio", "rmdir_failed", "errno=%d", errno);
    stress_pass("tmpfsio", "files=%d empty_files=160 sparse=1 bytes=%llu elapsed_ms=%llu",
                created, (unsigned long long)bytes,
                (unsigned long long)(now_ms() - start));
    return 0;

fail:
    {
        char cmdpath[192];
        int n;
        /* Best-effort cleanup; diagnosis above is the authoritative result. */
        for (n = 0; n < files; n++) {
            snprintf(cmdpath, sizeof(cmdpath), "%s/file.%d", dir, n);
            unlink(cmdpath);
            snprintf(cmdpath, sizeof(cmdpath), "%s/file.%d.renamed", dir, n);
            unlink(cmdpath);
        }
        snprintf(cmdpath, sizeof(cmdpath), "%s/sparse", dir);
        unlink(cmdpath);
        rmdir(dir);
    }
    return 1;
}

struct scan_stats {
    uint64_t dirs;
    uint64_t files;
    uint64_t reads;
    uint64_t bytes;
    uint64_t errors;
    uint64_t cap;
};

static void scan_tree(const char *path, int depth, int max_depth, struct scan_stats *stats)
{
    DIR *dir;
    struct dirent *de;

    if (stats->dirs + stats->files >= stats->cap)
        return;
    dir = opendir(path);
    if (dir == NULL) {
        stats->errors++;
        return;
    }
    stats->dirs++;
    while ((de = readdir(dir)) != NULL) {
        char child[4096];
        struct stat st;
        int len;

        if (strcmp(de->d_name, ".") == 0 || strcmp(de->d_name, "..") == 0)
            continue;
        if (stats->dirs + stats->files >= stats->cap)
            break;
        len = snprintf(child, sizeof(child), "%s/%s", path, de->d_name);
        if (len < 0 || (size_t)len >= sizeof(child)) {
            stats->errors++;
            continue;
        }
        if (lstat(child, &st) != 0) {
            stats->errors++;
            continue;
        }
        if (S_ISDIR(st.st_mode)) {
            if (depth < max_depth)
                scan_tree(child, depth + 1, max_depth, stats);
        } else if (S_ISREG(st.st_mode)) {
            char buf[2048];
            ssize_t ret;
            int fd;

            stats->files++;
            fd = open(child, O_RDONLY | O_CLOEXEC);
            if (fd < 0) {
                stats->errors++;
                continue;
            }
            ret = read(fd, buf, sizeof(buf));
            if (ret < 0)
                stats->errors++;
            else {
                stats->reads++;
                stats->bytes += (uint64_t)ret;
            }
            close(fd);
        }
    }
    closedir(dir);
}

static int cmd_procscan(int loops)
{
    static const char *const keys[] = {
        "/proc/version",
        "/proc/cpuinfo",
        "/proc/meminfo",
        "/proc/stat",
        "/proc/uptime",
        "/proc/self/status",
    };
    struct scan_stats totals;
    uint64_t start = now_ms();
    int loop;

    memset(&totals, 0, sizeof(totals));
    for (loop = 0; loop < loops; loop++) {
        struct scan_stats one;
        size_t key_index;

        memset(&one, 0, sizeof(one));
        one.cap = 1600;
        scan_tree("/proc", 0, 4, &one);
        scan_tree("/sys", 0, 5, &one);
        totals.dirs += one.dirs;
        totals.files += one.files;
        totals.reads += one.reads;
        totals.bytes += one.bytes;
        totals.errors += one.errors;
        for (key_index = 0; key_index < ARRAY_SIZE(keys); key_index++) {
            size_t bytes = 0;

            if (read_key_file(keys[key_index], &bytes) != 0)
                return stress_fail("procscan", "key_file_failed", "loop=%d path=%s errno=%d",
                                   loop, keys[key_index], errno);
        }
    }
    stress_pass("procscan", "loops=%d dirs=%llu files=%llu reads=%llu bytes=%llu transient_errors=%llu elapsed_ms=%llu",
                loops, (unsigned long long)totals.dirs,
                (unsigned long long)totals.files,
                (unsigned long long)totals.reads,
                (unsigned long long)totals.bytes,
                (unsigned long long)totals.errors,
                (unsigned long long)(now_ms() - start));
    return 0;
}

#define MEM_SEGMENTS 32

static int cmd_mempressure(int percent, int rounds)
{
    long memtotal_kb = read_memtotal_kb();
    uint64_t memtotal;
    uint64_t target;
    uint64_t reserve = UINT64_C(96) * 1024 * 1024;
    uint64_t start = now_ms();
    uint64_t total_touched = 0;
    size_t page = (size_t)sysconf(_SC_PAGESIZE);
    int round;
    int madvise_enosys = 0;

    if (memtotal_kb <= 0)
        return stress_fail("mempressure", "memtotal_unavailable", NULL);
    memtotal = (uint64_t)memtotal_kb * 1024;
    target = memtotal * (uint64_t)percent / 100;
    if (memtotal > reserve && target > memtotal - reserve)
        target = memtotal - reserve;
    target &= ~((uint64_t)page - 1);
    if (target < UINT64_C(16) * 1024 * 1024)
        return stress_fail("mempressure", "target_too_small", "target=%llu memtotal=%llu",
                           (unsigned long long)target, (unsigned long long)memtotal);
    for (round = 0; round < rounds; round++) {
        unsigned char *segments[MEM_SEGMENTS];
        size_t lengths[MEM_SEGMENTS];
        uint64_t anon_bytes = (target / 2) & ~((uint64_t)page - 1);
        uint64_t file_bytes = target - anon_bytes;
        uint64_t salt = UINT64_C(2000) + (uint64_t)round;
        char path[128];
        uint64_t hash = UINT64_C(1469598103934665603);
        uint64_t pos;
        int fd = -1;
        int seg;
        int ok = 1;

        memset(segments, 0, sizeof(segments));
        memset(lengths, 0, sizeof(lengths));
        {
            uint64_t base = anon_bytes / MEM_SEGMENTS;

            base &= ~((uint64_t)page - 1);
            for (seg = 0; seg < MEM_SEGMENTS; seg++) {
                uint64_t part = base;
                uint64_t page_index;

                if (seg == MEM_SEGMENTS - 1)
                    part = anon_bytes - base * (MEM_SEGMENTS - 1);
                if (part == 0)
                    break;
                lengths[seg] = (size_t)part;
                segments[seg] = mmap(NULL, lengths[seg], PROT_READ | PROT_WRITE,
                                     MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
                if (segments[seg] == MAP_FAILED) {
                    stress_fail("mempressure", "anon_mmap_failed", "round=%d seg=%d errno=%d",
                                round, seg, errno);
                    ok = 0;
                    break;
                }
                for (page_index = 0; page_index < lengths[seg]; page_index += page)
                    segments[seg][page_index] = pattern_byte(page_index, salt + (uint64_t)seg);
            }
        }
        if (ok) {
            snprintf(path, sizeof(path), "/tmp/mempressure.%ld", (long)getpid());
            fd = open(path, O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0600);
            if (fd < 0) {
                stress_fail("mempressure", "tmpfs_create_failed", "errno=%d", errno);
                ok = 0;
            } else {
                unsigned char buf[16384];

                pos = 0;
                while (pos < file_bytes) {
                    size_t chunk = sizeof(buf);
                    size_t i;

                    if ((uint64_t)chunk > file_bytes - pos)
                        chunk = (size_t)(file_bytes - pos);
                    for (i = 0; i < chunk; i++)
                        buf[i] = pattern_byte(pos + i, salt + 77);
                    if (write_all(fd, buf, chunk) != 0) {
                        stress_fail("mempressure", "tmpfs_write_failed", "round=%d pos=%llu errno=%d",
                                    round, (unsigned long long)pos, errno);
                        ok = 0;
                        break;
                    }
                    hash = fnv1a64_update(hash, buf, chunk);
                    pos += chunk;
                }
                close(fd);
                fd = -1;
            }
        }
        if (ok) {
            int seg2;

            for (seg2 = 0; seg2 < MEM_SEGMENTS && segments[seg2] != NULL; seg2++) {
                size_t page_index;

                for (page_index = 0; page_index < lengths[seg2]; page_index += page) {
                    if (segments[seg2][page_index] != pattern_byte(page_index, salt + (uint64_t)seg2)) {
                        stress_fail("mempressure", "anon_data_mismatch", "round=%d seg=%d page=%zu",
                                    round, seg2, page_index / page);
                        ok = 0;
                        break;
                    }
                }
                if (!ok)
                    break;
            }
        }
        if (ok) {
            uint64_t read_hash = UINT64_C(1469598103934665603);
            unsigned char buf[16384];
            uint64_t rpos = 0;
            int bad = 0;

            fd = open(path, O_RDONLY | O_CLOEXEC);
            if (fd < 0) {
                stress_fail("mempressure", "tmpfs_reopen_failed", "errno=%d", errno);
                ok = 0;
            } else {
                for (;;) {
                    ssize_t ret = read(fd, buf, sizeof(buf));
                    ssize_t i;

                    if (ret < 0) {
                        if (errno == EINTR)
                            continue;
                        stress_fail("mempressure", "tmpfs_read_failed", "errno=%d", errno);
                        ok = 0;
                        break;
                    }
                    if (ret == 0)
                        break;
                    for (i = 0; i < ret; i++) {
                        if (buf[i] != pattern_byte(rpos + (uint64_t)i, salt + 77)) {
                            bad = 1;
                            break;
                        }
                    }
                    if (bad) {
                        stress_fail("mempressure", "tmpfs_data_mismatch", "round=%d pos=%llu",
                                    round, (unsigned long long)rpos);
                        ok = 0;
                        break;
                    }
                    read_hash = fnv1a64_update(read_hash, buf, (size_t)ret);
                    rpos += (uint64_t)ret;
                }
                close(fd);
                fd = -1;
                if (ok && (rpos != file_bytes || read_hash != hash)) {
                    stress_fail("mempressure", "tmpfs_hash_mismatch", "round=%d", round);
                    ok = 0;
                }
            }
        }
        unlink(path);
        for (seg = 0; seg < MEM_SEGMENTS; seg++) {
            if (segments[seg] != NULL) {
                if (ok && madvise_enosys == 0) {
                    if (madvise(segments[seg], lengths[seg], MADV_DONTNEED) != 0) {
                        if (errno == ENOSYS) {
                            madvise_enosys = 1;
                        } else {
                            stress_fail("mempressure", "madvise_failed", "round=%d seg=%d errno=%d",
                                        round, seg, errno);
                            ok = 0;
                        }
                    } else if (segments[seg][0] != 0) {
                        stress_fail("mempressure", "madvise_not_zero", "round=%d seg=%d", round, seg);
                        ok = 0;
                    }
                }
                munmap(segments[seg], lengths[seg]);
            }
        }
        if (!ok)
            return 1;
        total_touched += target;
    }
    stress_pass("mempressure", "rounds=%d memtotal_bytes=%llu target_bytes=%llu touched_bytes=%llu madvise=%s elapsed_ms=%llu",
                rounds, (unsigned long long)memtotal, (unsigned long long)target,
                (unsigned long long)total_touched, madvise_enosys ? "enosys" : "exercised",
                (unsigned long long)(now_ms() - start));
    return 0;
}

static int futex_available(void)
{
    volatile int word = 0;
    long ret;

    errno = 0;
    ret = syscall(SYS_futex, (const int *)&word, FUTEX_WAIT, 1, NULL, NULL, 0);
    if (ret < 0 && errno == ENOSYS)
        return 0;
    /* With a zero word and nonzero expected value the correct result is
     * EAGAIN.  Other non-ENOSYS errno values still prove that the syscall
     * dispatch exists; pthread use will expose semantic failures loudly. */
    return 1;
}

struct yield_shared {
    unsigned long long start;
    unsigned long long counter;
    unsigned long long done;
    unsigned long long yield_errors;
};

static int child_yield_loop(struct yield_shared *shared, int iterations)
{
    int i;

    while (__atomic_load_n(&shared->start, __ATOMIC_ACQUIRE) == 0)
        sched_yield();
    for (i = 0; i < iterations; i++) {
        __atomic_add_fetch(&shared->counter, 1, __ATOMIC_RELAXED);
        if ((i % 3) == 0 && sched_yield() != 0) {
            __atomic_add_fetch(&shared->yield_errors, 1, __ATOMIC_RELAXED);
            return 52;
        }
    }
    __atomic_add_fetch(&shared->done, 1, __ATOMIC_RELEASE);
    return 0;
}

static int cmd_schedyield(int children, int iterations)
{
    size_t page = (size_t)sysconf(_SC_PAGESIZE);
    struct yield_shared *shared;
    pid_t pids[8];
    uint64_t start;
    uint64_t expected;
    int launched = 0;
    int i;

    if (children < 1 || children > (int)ARRAY_SIZE(pids))
        return stress_fail("schedyield", "bad_children", "children=%d", children);
    shared = mmap(NULL, page, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
    if (shared == MAP_FAILED)
        return stress_fail("schedyield", "shared_mmap_failed", "errno=%d", errno);
    memset(shared, 0, sizeof(*shared));
    for (i = 0; i < children; i++) {
        pid_t pid = fork();

        if (pid < 0) {
            int saved = errno;
            int j;

            for (j = 0; j < launched; j++)
                kill(pids[j], SIGKILL);
            for (j = 0; j < launched; j++)
                waitpid(pids[j], NULL, 0);
            munmap(shared, page);
            return stress_fail("schedyield", "fork_failed", "child=%d errno=%d", i, saved);
        }
        if (pid == 0)
            _exit(child_yield_loop(shared, iterations));
        pids[launched++] = pid;
    }
    start = now_ms();
    __atomic_store_n(&shared->start, 1, __ATOMIC_RELEASE);
    if (child_yield_loop(shared, iterations) != 0) {
        munmap(shared, page);
        return stress_fail("schedyield", "parent_yield_failed", "errno=%d", errno);
    }
    {
        int remaining = launched;
        uint64_t deadline = now_ms() + 10000;

        while (remaining > 0) {
            int reaped = 0;

            for (i = 0; i < launched; i++) {
                int status;
                pid_t ret;

                if (pids[i] <= 0)
                    continue;
                ret = waitpid(pids[i], &status, WNOHANG);
                if (ret == pids[i]) {
                    pids[i] = -1;
                    remaining--;
                    reaped = 1;
                    if (!WIFEXITED(status) || WEXITSTATUS(status) != 0) {
                        munmap(shared, page);
                        return stress_fail("schedyield", "child_status", "child=%d status=0x%x", i, status);
                    }
                } else if (ret < 0 && errno != EINTR) {
                    munmap(shared, page);
                    return stress_fail("schedyield", "wait_failed", "errno=%d", errno);
                }
            }
            if (remaining > 0) {
                if (now_ms() > deadline) {
                    for (i = 0; i < launched; i++) {
                        if (pids[i] > 0)
                            kill(pids[i], SIGKILL);
                    }
                    munmap(shared, page);
                    return stress_fail("schedyield", "child_timeout", "remaining=%d", remaining);
                }
                if (!reaped)
                    usleep(1000);
            }
        }
    }
    expected = (uint64_t)(children + 1) * (uint64_t)iterations;
    if (__atomic_load_n(&shared->counter, __ATOMIC_ACQUIRE) != expected ||
        __atomic_load_n(&shared->done, __ATOMIC_ACQUIRE) != (unsigned long long)(children + 1) ||
        __atomic_load_n(&shared->yield_errors, __ATOMIC_ACQUIRE) != 0) {
        int rc = stress_fail("schedyield", "shared_counter_mismatch",
                             "counter=%llu expected=%llu done=%llu yield_errors=%llu",
                             (unsigned long long)shared->counter,
                             (unsigned long long)expected,
                             (unsigned long long)shared->done,
                             (unsigned long long)shared->yield_errors);
        munmap(shared, page);
        return rc;
    }
    stress_pass("schedyield", "children=%d iterations=%d increments=%llu elapsed_ms=%llu",
                children, iterations, (unsigned long long)expected,
                (unsigned long long)(now_ms() - start));
    munmap(shared, page);
    return 0;
}

struct sched_shared {
    pthread_mutex_t mutex;
    pthread_barrier_t barrier;
    uint64_t counter;
    int iterations;
};

static void *sched_worker(void *arg)
{
    struct sched_shared *shared = arg;
    int i;

    pthread_barrier_wait(&shared->barrier);
    for (i = 0; i < shared->iterations; i++) {
        pthread_mutex_lock(&shared->mutex);
        shared->counter++;
        pthread_mutex_unlock(&shared->mutex);
        if ((i % 37) == 0)
            sched_yield();
    }
    return NULL;
}

static int cmd_schedmutex(int threads, int iterations)
{
    struct sched_shared shared;
    pthread_t tids[8];
    uint64_t start = now_ms();
    int i;

    if (!futex_available()) {
        stress_skip("schedmutex", "reason=futex_unavailable");
        return 0;
    }
    if (threads < 2 || threads > (int)ARRAY_SIZE(tids))
        return stress_fail("schedmutex", "bad_threads", "threads=%d", threads);
    memset(&shared, 0, sizeof(shared));
    shared.iterations = iterations;
    if (pthread_mutex_init(&shared.mutex, NULL) != 0 ||
        pthread_barrier_init(&shared.barrier, NULL, (unsigned)threads + 1) != 0)
        return stress_fail("schedmutex", "init_failed", NULL);
    for (i = 0; i < threads; i++) {
        int ret = pthread_create(&tids[i], NULL, sched_worker, &shared);

        if (ret != 0)
            return stress_fail("schedmutex", "pthread_create_failed", "thread=%d error=%d", i, ret);
    }
    pthread_barrier_wait(&shared.barrier);
    for (i = 0; i < threads; i++) {
        int ret = pthread_join(tids[i], NULL);

        if (ret != 0)
            return stress_fail("schedmutex", "pthread_join_failed", "thread=%d error=%d", i, ret);
    }
    if (shared.counter != (uint64_t)threads * (uint64_t)iterations)
        return stress_fail("schedmutex", "counter_mismatch", "got=%llu expected=%llu",
                           (unsigned long long)shared.counter,
                           (unsigned long long)((uint64_t)threads * (uint64_t)iterations));
    pthread_barrier_destroy(&shared.barrier);
    pthread_mutex_destroy(&shared.mutex);
    stress_pass("schedmutex", "threads=%d iterations=%d increments=%llu elapsed_ms=%llu",
                threads, iterations, (unsigned long long)shared.counter,
                (unsigned long long)(now_ms() - start));
    return 0;
}

static atomic_int soak_stop;
static atomic_int soak_errors;
static atomic_ulong soak_mmap_ops;
static atomic_ulong soak_file_ops;
static atomic_ulong soak_proc_ops;
static atomic_ulong soak_sched_ops;
static pthread_mutex_t soak_error_mutex = PTHREAD_MUTEX_INITIALIZER;
static char soak_first_error[192];

static void soak_record_error(const char *fmt, ...)
{
    va_list ap;
    int old = atomic_fetch_add(&soak_errors, 1);

    if (old == 0) {
        pthread_mutex_lock(&soak_error_mutex);
        va_start(ap, fmt);
        vsnprintf(soak_first_error, sizeof(soak_first_error), fmt, ap);
        va_end(ap);
        pthread_mutex_unlock(&soak_error_mutex);
    }
    if (old >= 20)
        atomic_store(&soak_stop, 1);
}

static int soak_should_run(void)
{
    return !atomic_load(&soak_stop);
}

static void *soak_mmap_worker(void *arg)
{
    uint64_t rnd = UINT64_C(0x83e5ca671e2293bb) ^ (uintptr_t)arg;
    size_t page = (size_t)sysconf(_SC_PAGESIZE);

    while (soak_should_run()) {
        size_t len = (1 + (size_t)(xorshift64(&rnd) % 32)) * page;
        uint64_t seed = xorshift64(&rnd);
        unsigned char *p = mmap(NULL, len, PROT_READ | PROT_WRITE,
                                MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);

        if (p == MAP_FAILED) {
            soak_record_error("mmap_errno_%d", errno);
            usleep(2000);
            continue;
        }
        fill_mapping_sample(p, len, seed);
        if (verify_mapping_sample(p, len, seed) != 0)
            soak_record_error("mmap_data_mismatch");
        munmap(p, len);
        atomic_fetch_add(&soak_mmap_ops, 1);
        if ((atomic_load(&soak_mmap_ops) & 0x3f) == 0)
            sched_yield();
    }
    return NULL;
}

static void *soak_file_worker(void *arg)
{
    uint64_t rnd = UINT64_C(0xa511f5a83d77df69) ^ (uintptr_t)arg;
    uint64_t iteration = 0;

    (void)arg;
    while (soak_should_run()) {
        char path[128];
        uint64_t len = 4096 + xorshift64(&rnd) % (48 * 1024);
        uint64_t salt = xorshift64(&rnd);
        uint64_t hash = 0;
        int fd;
        int ret;

        snprintf(path, sizeof(path), "/tmp/soakfile.%ld.%llu", (long)getpid(),
                 (unsigned long long)iteration++);
        fd = open(path, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0600);
        if (fd < 0) {
            soak_record_error("file_create_errno_%d", errno);
            usleep(2000);
            continue;
        }
        if (write_pattern_file(fd, len, salt, &hash) != 0) {
            soak_record_error("file_write_errno_%d", errno);
            close(fd);
            unlink(path);
            continue;
        }
        close(fd);
        ret = verify_pattern_file(path, len, salt, hash);
        if (ret != 0)
            soak_record_error("file_verify_detail_%d", ret);
        unlink(path);
        atomic_fetch_add(&soak_file_ops, 1);
    }
    return NULL;
}

static void *soak_proc_worker(void *arg)
{
    static const char *const keys[] = {
        "/proc/version",
        "/proc/cpuinfo",
        "/proc/meminfo",
        "/proc/stat",
        "/proc/uptime",
        "/proc/self/status",
    };

    (void)arg;
    while (soak_should_run()) {
        size_t i;

        for (i = 0; i < ARRAY_SIZE(keys) && soak_should_run(); i++) {
            size_t bytes;

            if (read_key_file(keys[i], &bytes) != 0)
                soak_record_error("proc_key_%zu_errno_%d", i, errno);
        }
        atomic_fetch_add(&soak_proc_ops, 1);
        sched_yield();
    }
    return NULL;
}

struct soak_sched_shared {
    pthread_mutex_t mutex;
    uint64_t counter;
};

static void *soak_sched_worker(void *arg)
{
    struct soak_sched_shared *shared = arg;
    uint64_t local = 0;

    while (soak_should_run()) {
        pthread_mutex_lock(&shared->mutex);
        shared->counter++;
        pthread_mutex_unlock(&shared->mutex);
        atomic_fetch_add(&soak_sched_ops, 1);
        local++;
        if ((local & 0x1f) == 0)
            sched_yield();
    }
    return NULL;
}

static int soak_forkexec_process(int duration_ms)
{
    uint64_t end = now_ms() + (uint64_t)duration_ms;
    uint64_t forks = 0;

    while (now_ms() < end) {
        int do_exec = (forks & 1) == 0;
        pid_t pid = fork();

        if (pid < 0) {
            stress_fail("mixedsoak_forkworker", "fork_failed", "errno=%d", errno);
            _exit(41);
        }
        if (pid == 0) {
            if (do_exec) {
                execl("/bin/busybox", "busybox", "true", (char *)NULL);
                _exit(120);
            }
            _exit(0);
        }
        {
            int status;
            pid_t ret;

            do {
                ret = waitpid(pid, &status, 0);
            } while (ret < 0 && errno == EINTR);
            if (ret < 0 || !WIFEXITED(status) || WEXITSTATUS(status) != 0) {
                stress_fail("mixedsoak_forkworker", "bad_child", "status=0x%x", status);
                _exit(42);
            }
        }
        forks++;
        usleep(3000);
    }
    stress_info("mixedsoak_forkworker", "forks=%llu", (unsigned long long)forks);
    _exit(forks == 0 ? 43 : 0);
}

struct soak_process_shared {
    unsigned long long stop;
    unsigned long long errors;
    unsigned long long error_mask;
    unsigned long long mmap_ops;
    unsigned long long file_ops;
    unsigned long long syscall_ops;
    unsigned long long sched_ops;
    unsigned long long sched_counter;
};

#define SOAKP_ERR_MMAP (1ULL << 0)
#define SOAKP_ERR_FILE (1ULL << 1)
#define SOAKP_ERR_SYSCALL (1ULL << 2)
#define SOAKP_ERR_SCHED (1ULL << 3)
#define SOAKP_ERR_FORKEXEC (1ULL << 4)
#define SOAKP_ERR_PIPE (1ULL << 5)
#define SOAKP_ERR_WORKER (1ULL << 6)

static void soakp_error(struct soak_process_shared *shared, unsigned long long bit)
{
    unsigned long long errors;

    __atomic_or_fetch(&shared->error_mask, bit, __ATOMIC_RELAXED);
    errors = __atomic_add_fetch(&shared->errors, 1, __ATOMIC_RELAXED);
    if (errors >= 20)
        __atomic_store_n(&shared->stop, 1, __ATOMIC_RELEASE);
}

static int soakp_running(struct soak_process_shared *shared, uint64_t end)
{
    return __atomic_load_n(&shared->stop, __ATOMIC_ACQUIRE) == 0 && now_ms() < end;
}

static int soakp_mmap_worker(struct soak_process_shared *shared, uint64_t end)
{
    uint64_t rnd = UINT64_C(0x83e5ca671e2293bb) ^ (uint64_t)getpid();
    size_t page = (size_t)sysconf(_SC_PAGESIZE);

    while (soakp_running(shared, end)) {
        size_t len = (1 + (size_t)(xorshift64(&rnd) % 32)) * page;
        uint64_t seed = xorshift64(&rnd);
        unsigned char *p = mmap(NULL, len, PROT_READ | PROT_WRITE,
                                MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);

        if (p == MAP_FAILED) {
            soakp_error(shared, SOAKP_ERR_MMAP);
            usleep(2000);
            continue;
        }
        fill_mapping_sample(p, len, seed);
        if (verify_mapping_sample(p, len, seed) != 0)
            soakp_error(shared, SOAKP_ERR_MMAP);
        if (munmap(p, len) != 0)
            soakp_error(shared, SOAKP_ERR_MMAP);
        __atomic_add_fetch(&shared->mmap_ops, 1, __ATOMIC_RELAXED);
    }
    return 0;
}

static int soakp_file_worker(struct soak_process_shared *shared, uint64_t end)
{
    uint64_t rnd = UINT64_C(0xa511f5a83d77df69) ^ (uint64_t)getpid();
    uint64_t iteration = 0;

    while (soakp_running(shared, end)) {
        char path[128];
        uint64_t len = 4096 + xorshift64(&rnd) % (48 * 1024);
        uint64_t salt = xorshift64(&rnd);
        uint64_t hash = 0;
        int fd;
        int ret;

        snprintf(path, sizeof(path), "/tmp/soakfile.%ld.%llu", (long)getpid(),
                 (unsigned long long)iteration++);
        fd = open(path, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0600);
        if (fd < 0) {
            soakp_error(shared, SOAKP_ERR_FILE);
            usleep(2000);
            continue;
        }
        if (write_pattern_file(fd, len, salt, &hash) != 0) {
            soakp_error(shared, SOAKP_ERR_FILE);
            close(fd);
            unlink(path);
            continue;
        }
        close(fd);
        ret = verify_pattern_file(path, len, salt, hash);
        if (ret != 0)
            soakp_error(shared, SOAKP_ERR_FILE);
        if (unlink(path) != 0)
            soakp_error(shared, SOAKP_ERR_FILE);
        __atomic_add_fetch(&shared->file_ops, 1, __ATOMIC_RELAXED);
    }
    return 0;
}

static int soakp_syscall_worker(struct soak_process_shared *shared, uint64_t end)
{
    int proc_available = access("/proc/version", R_OK) == 0;
    uint64_t local = 0;

    while (soakp_running(shared, end)) {
        if (proc_available) {
            static const char *const keys[] = {
                "/proc/version",
                "/proc/cpuinfo",
                "/proc/meminfo",
                "/proc/stat",
                "/proc/uptime",
                "/proc/self/status",
            };
            size_t i;

            for (i = 0; i < ARRAY_SIZE(keys); i++) {
                size_t bytes;

                if (read_key_file(keys[i], &bytes) != 0)
                    soakp_error(shared, SOAKP_ERR_SYSCALL);
            }
        } else {
            struct sysinfo si;
            struct timespec ts;
            char byte;
            int fd;

            if (sysinfo(&si) != 0)
                soakp_error(shared, SOAKP_ERR_SYSCALL);
            if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0)
                soakp_error(shared, SOAKP_ERR_SYSCALL);
            fd = open("/dev/null", O_RDONLY | O_CLOEXEC);
            if (fd < 0 || read(fd, &byte, 1) != 0) {
                soakp_error(shared, SOAKP_ERR_SYSCALL);
                if (fd >= 0)
                    close(fd);
            } else {
                close(fd);
            }
            (void)getpid();
            (void)getppid();
        }
        local++;
        __atomic_add_fetch(&shared->syscall_ops, 1, __ATOMIC_RELAXED);
        if ((local & 0x3f) == 0) {
            struct timespec req = { .tv_sec = 0, .tv_nsec = 100000 };

            if (syscall(SYS_nanosleep, &req, NULL) != 0 && errno != EINTR)
                soakp_error(shared, SOAKP_ERR_SYSCALL);
        }
    }
    return 0;
}

static int soakp_sched_worker(struct soak_process_shared *shared, uint64_t end)
{
    uint64_t local = 0;

    while (soakp_running(shared, end)) {
        __atomic_add_fetch(&shared->sched_counter, 1, __ATOMIC_RELAXED);
        __atomic_add_fetch(&shared->sched_ops, 1, __ATOMIC_RELAXED);
        local++;
        if ((local % 5) == 0 && sched_yield() != 0)
            soakp_error(shared, SOAKP_ERR_SCHED);
    }
    return 0;
}

static int soakp_worker(struct soak_process_shared *shared, int kind, uint64_t end)
{
    switch (kind) {
    case 0:
        return soakp_mmap_worker(shared, end);
    case 1:
        return soakp_file_worker(shared, end);
    case 2:
        return soakp_syscall_worker(shared, end);
    case 3:
    case 4:
        return soakp_sched_worker(shared, end);
    default:
        return 63;
    }
}

static void soakp_reap_workers(struct soak_process_shared *shared, pid_t *pids, int count)
{
    int remaining = count;
    uint64_t deadline = now_ms() + 5000;

    while (remaining > 0) {
        int reaped = 0;
        int i;

        for (i = 0; i < count; i++) {
            int status;
            pid_t ret;

            if (pids[i] <= 0)
                continue;
            ret = waitpid(pids[i], &status, WNOHANG);
            if (ret == pids[i]) {
                pids[i] = -1;
                remaining--;
                reaped = 1;
                if (!WIFEXITED(status) || WEXITSTATUS(status) != 0)
                    soakp_error(shared, SOAKP_ERR_WORKER);
            } else if (ret < 0 && errno != EINTR) {
                soakp_error(shared, SOAKP_ERR_WORKER);
                pids[i] = -1;
                remaining--;
                reaped = 1;
            }
        }
        if (remaining > 0) {
            if (now_ms() >= deadline) {
                for (int i = 0; i < count; i++) {
                    if (pids[i] > 0) {
                        kill(pids[i], SIGKILL);
                        waitpid(pids[i], NULL, 0);
                    }
                }
                soakp_error(shared, SOAKP_ERR_WORKER);
                return;
            }
            if (!reaped)
                usleep(1000);
        }
    }
}

static int cmd_mixedsoak_processes(int duration_seconds)
{
    size_t page = (size_t)sysconf(_SC_PAGESIZE);
    struct soak_process_shared *shared;
    pid_t workers[5];
    int worker_count = 0;
    uint64_t start;
    uint64_t end;
    uint64_t next_progress;
    uint64_t forks = 0;
    uint64_t pipes = 0;
    int kind;

    stress_info("mixedsoak", "implementation=processes reason=futex_unavailable");
    shared = mmap(NULL, page, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
    if (shared == MAP_FAILED)
        return stress_fail("mixedsoak", "shared_mmap_failed", "errno=%d", errno);
    memset(shared, 0, sizeof(*shared));
    start = now_ms();
    end = start + (uint64_t)duration_seconds * 1000;
    next_progress = start + 15000;
    for (kind = 0; kind < 5; kind++) {
        pid_t pid = fork();

        if (pid < 0) {
            soakp_error(shared, SOAKP_ERR_WORKER);
            break;
        }
        if (pid == 0)
            _exit(soakp_worker(shared, kind, end));
        workers[worker_count++] = pid;
    }

    while (now_ms() < end && __atomic_load_n(&shared->stop, __ATOMIC_ACQUIRE) == 0) {
        int do_exec = (forks & 1) == 0;
        pid_t pid = fork();

        if (pid < 0) {
            soakp_error(shared, SOAKP_ERR_FORKEXEC);
            break;
        }
        if (pid == 0) {
            if (do_exec) {
                execl("/bin/busybox", "busybox", "true", (char *)NULL);
                _exit(120);
            }
            _exit(0);
        }
        {
            int status;
            pid_t ret;

            do {
                ret = waitpid(pid, &status, 0);
            } while (ret < 0 && errno == EINTR);
            if (ret < 0 || !WIFEXITED(status) || WEXITSTATUS(status) != 0)
                soakp_error(shared, SOAKP_ERR_FORKEXEC);
        }
        forks++;
        __atomic_add_fetch(&shared->syscall_ops, 0, __ATOMIC_RELAXED);
        if ((forks % 20) == 0) {
            int pipe_ret = pipe_one_round((int)(forks & 0x7fffffff), 16384);

            if (pipe_ret != 0)
                soakp_error(shared, SOAKP_ERR_PIPE);
            else
                pipes++;
        }
        if (now_ms() >= next_progress) {
            stress_info("mixedsoak_progress", "elapsed_ms=%llu errors=%llu mmap_ops=%llu file_ops=%llu syscall_ops=%llu sched_ops=%llu forks=%llu pipes=%llu",
                        (unsigned long long)(now_ms() - start),
                        (unsigned long long)shared->errors,
                        (unsigned long long)shared->mmap_ops,
                        (unsigned long long)shared->file_ops,
                        (unsigned long long)shared->syscall_ops,
                        (unsigned long long)shared->sched_ops,
                        (unsigned long long)forks,
                        (unsigned long long)pipes);
            next_progress += 15000;
        }
        {
            struct timespec req = { .tv_sec = 0, .tv_nsec = 2000000 };

            if (syscall(SYS_nanosleep, &req, NULL) != 0 && errno != EINTR)
                soakp_error(shared, SOAKP_ERR_SYSCALL);
        }
    }
    __atomic_store_n(&shared->stop, 1, __ATOMIC_RELEASE);
    soakp_reap_workers(shared, workers, worker_count);

    if (__atomic_load_n(&shared->errors, __ATOMIC_ACQUIRE) != 0) {
        int rc = stress_fail("mixedsoak", "process_worker_errors",
                             "errors=%llu mask=0x%llx mmap_ops=%llu file_ops=%llu syscall_ops=%llu sched_ops=%llu forks=%llu pipes=%llu",
                             (unsigned long long)shared->errors,
                             (unsigned long long)shared->error_mask,
                             (unsigned long long)shared->mmap_ops,
                             (unsigned long long)shared->file_ops,
                             (unsigned long long)shared->syscall_ops,
                             (unsigned long long)shared->sched_ops,
                             (unsigned long long)forks,
                             (unsigned long long)pipes);
        munmap(shared, page);
        return rc;
    }
    if (shared->mmap_ops == 0 || shared->file_ops == 0 || shared->syscall_ops == 0 ||
        shared->sched_ops == 0 || forks == 0) {
        int rc = stress_fail("mixedsoak", "no_progress",
                             "mmap_ops=%llu file_ops=%llu syscall_ops=%llu sched_ops=%llu forks=%llu",
                             (unsigned long long)shared->mmap_ops,
                             (unsigned long long)shared->file_ops,
                             (unsigned long long)shared->syscall_ops,
                             (unsigned long long)shared->sched_ops,
                             (unsigned long long)forks);
        munmap(shared, page);
        return rc;
    }
    stress_pass("mixedsoak", "implementation=processes duration_s=%d mmap_ops=%llu file_ops=%llu syscall_ops=%llu sched_ops=%llu sched_increments=%llu forks=%llu pipes=%llu elapsed_ms=%llu",
                duration_seconds,
                (unsigned long long)shared->mmap_ops,
                (unsigned long long)shared->file_ops,
                (unsigned long long)shared->syscall_ops,
                (unsigned long long)shared->sched_ops,
                (unsigned long long)shared->sched_counter,
                (unsigned long long)forks,
                (unsigned long long)pipes,
                (unsigned long long)(now_ms() - start));
    munmap(shared, page);
    return 0;
}

static int cmd_mixedsoak_threads(int duration_seconds)
{
    pthread_t mmap_thread;
    pthread_t file_thread;
    pthread_t proc_thread;
    pthread_t sched_thread_a;
    pthread_t sched_thread_b;
    struct soak_sched_shared sched_shared;
    uint64_t start;
    uint64_t end;
    pid_t forkworker;
    int created = 0;
    uint64_t next_progress;
    int join_failed = 0;
    int forkworker_bad = 0;

    atomic_store(&soak_stop, 0);
    atomic_store(&soak_errors, 0);
    atomic_store(&soak_mmap_ops, 0);
    atomic_store(&soak_file_ops, 0);
    atomic_store(&soak_proc_ops, 0);
    atomic_store(&soak_sched_ops, 0);
    soak_first_error[0] = '\0';
    memset(&sched_shared, 0, sizeof(sched_shared));
    pthread_mutex_init(&sched_shared.mutex, NULL);

    forkworker = fork();
    if (forkworker < 0)
        return stress_fail("mixedsoak", "forkworker_create_failed", "errno=%d", errno);
    if (forkworker == 0)
        soak_forkexec_process(duration_seconds * 1000);

    start = now_ms();
    end = start + (uint64_t)duration_seconds * 1000;
    next_progress = start + 15000;
    if (pthread_create(&mmap_thread, NULL, soak_mmap_worker, (void *)1) != 0)
        soak_record_error("create_mmap_thread_failed");
    else
        created |= 1;
    if (pthread_create(&file_thread, NULL, soak_file_worker, NULL) != 0)
        soak_record_error("create_file_thread_failed");
    else
        created |= 2;
    if (pthread_create(&proc_thread, NULL, soak_proc_worker, NULL) != 0)
        soak_record_error("create_proc_thread_failed");
    else
        created |= 4;
    if (pthread_create(&sched_thread_a, NULL, soak_sched_worker, &sched_shared) != 0)
        soak_record_error("create_sched_a_failed");
    else
        created |= 8;
    if (pthread_create(&sched_thread_b, NULL, soak_sched_worker, &sched_shared) != 0)
        soak_record_error("create_sched_b_failed");
    else
        created |= 16;

    while (now_ms() < end) {
        uint64_t now = now_ms();

        if (now >= next_progress) {
            stress_info("mixedsoak_progress", "elapsed_ms=%llu errors=%d mmap_ops=%lu file_ops=%lu proc_ops=%lu sched_ops=%lu",
                        (unsigned long long)(now - start), atomic_load(&soak_errors),
                        atomic_load(&soak_mmap_ops), atomic_load(&soak_file_ops),
                        atomic_load(&soak_proc_ops), atomic_load(&soak_sched_ops));
            next_progress += 15000;
        }
        usleep(20000);
    }
    atomic_store(&soak_stop, 1);
    if ((created & 1) != 0 && pthread_join(mmap_thread, NULL) != 0)
        join_failed = 1;
    if ((created & 2) != 0 && pthread_join(file_thread, NULL) != 0)
        join_failed = 1;
    if ((created & 4) != 0 && pthread_join(proc_thread, NULL) != 0)
        join_failed = 1;
    if ((created & 8) != 0 && pthread_join(sched_thread_a, NULL) != 0)
        join_failed = 1;
    if ((created & 16) != 0 && pthread_join(sched_thread_b, NULL) != 0)
        join_failed = 1;
    {
        int status;
        pid_t ret;
        uint64_t wait_end = now_ms() + 5000;

        for (;;) {
            ret = waitpid(forkworker, &status, WNOHANG);
            if (ret == forkworker)
                break;
            if (ret < 0 || now_ms() >= wait_end) {
                kill(forkworker, SIGKILL);
                waitpid(forkworker, &status, 0);
                forkworker_bad = 1;
                break;
            }
            usleep(10000);
        }
        if (!forkworker_bad && (!WIFEXITED(status) || WEXITSTATUS(status) != 0))
            forkworker_bad = 1;
    }
    pthread_mutex_destroy(&sched_shared.mutex);
    if (join_failed)
        return stress_fail("mixedsoak", "join_failed", NULL);
    if (forkworker_bad)
        return stress_fail("mixedsoak", "forkworker_failed", NULL);
    if (atomic_load(&soak_errors) != 0)
        return stress_fail("mixedsoak", "worker_errors", "errors=%d first=%s",
                           atomic_load(&soak_errors),
                           soak_first_error[0] != '\0' ? soak_first_error : "unknown");
    if (atomic_load(&soak_mmap_ops) == 0 || atomic_load(&soak_file_ops) == 0 ||
        atomic_load(&soak_proc_ops) == 0 || atomic_load(&soak_sched_ops) == 0)
        return stress_fail("mixedsoak", "no_progress", "mmap_ops=%lu file_ops=%lu proc_ops=%lu sched_ops=%lu",
                           atomic_load(&soak_mmap_ops), atomic_load(&soak_file_ops),
                           atomic_load(&soak_proc_ops), atomic_load(&soak_sched_ops));
    stress_pass("mixedsoak", "duration_s=%d mmap_ops=%lu file_ops=%lu proc_ops=%lu sched_ops=%lu sched_increments=%llu elapsed_ms=%llu",
                duration_seconds, atomic_load(&soak_mmap_ops), atomic_load(&soak_file_ops),
                atomic_load(&soak_proc_ops), atomic_load(&soak_sched_ops),
                (unsigned long long)sched_shared.counter,
                (unsigned long long)(now_ms() - start));
    return 0;
}

static int cmd_mixedsoak(int duration_seconds)
{
    if (!futex_available())
        return cmd_mixedsoak_processes(duration_seconds);
    stress_info("mixedsoak", "implementation=pthreads");
    return cmd_mixedsoak_threads(duration_seconds);
}

static void usage(const char *argv0)
{
    fprintf(stderr,
            "usage: %s TEST [ARGS...]\n"
            "tests:\n"
            "  cpureport\n"
            "  forkexec [rounds] [width]\n"
            "  mmapchurn [iterations]\n"
            "  pipeping [rounds] [bytes_per_round]\n"
            "  signalping [rounds]\n"
            "  timerchurn [iterations] [sleep_ns]\n"
            "  tmpfsio [files]\n"
            "  procscan [loops]\n"
            "  mempressure [percent] [rounds]\n"
            "  schedmutex [threads] [iterations]\n"
            "  mixedsoak [duration_seconds]\n",
            argv0);
}

static int parse_int(const char *s, int fallback)
{
    char *end = NULL;
    long value;

    if (s == NULL)
        return fallback;
    errno = 0;
    value = strtol(s, &end, 0);
    if (errno != 0 || end == s || *end != '\0' || value < 1 || value > 1000000000L)
        return fallback;
    return (int)value;
}

int main(int argc, char **argv)
{
    const char *test;
    int rc = 2;

    setvbuf(stdout, NULL, _IONBF, 0);
    setvbuf(stderr, NULL, _IONBF, 0);
    signal(SIGPIPE, SIG_IGN);
    if (argc < 2) {
        usage(argv[0]);
        return 2;
    }
    test = argv[1];
    if (getenv("STRESS_HELPER_BANNER") != NULL)
        stress_info("helper", "version=%s", STRESS_VERSION);

    if (strcmp(test, "cpureport") == 0)
        rc = cmd_cpureport();
    else if (strcmp(test, "forkexec") == 0)
        rc = cmd_forkexec(parse_int(argc > 2 ? argv[2] : NULL, 500),
                          parse_int(argc > 3 ? argv[3] : NULL, 2));
    else if (strcmp(test, "mmapchurn") == 0)
        rc = cmd_mmapchurn(parse_int(argc > 2 ? argv[2] : NULL, 1500));
    else if (strcmp(test, "pipeping") == 0)
        rc = cmd_pipeping(parse_int(argc > 2 ? argv[2] : NULL, 32),
                          (size_t)parse_int(argc > 3 ? argv[3] : NULL, 131072));
    else if (strcmp(test, "signalping") == 0)
        rc = cmd_signalping(parse_int(argc > 2 ? argv[2] : NULL, 400));
    else if (strcmp(test, "clocknanosleep") == 0)
        rc = cmd_clocknanosleep();
    else if (strcmp(test, "timerchurn") == 0)
        rc = cmd_timerchurn(parse_int(argc > 2 ? argv[2] : NULL, 700),
                            (long)parse_int(argc > 3 ? argv[3] : NULL, 250000));
    else if (strcmp(test, "tmpfsio") == 0)
        rc = cmd_tmpfsio(parse_int(argc > 2 ? argv[2] : NULL, 48));
    else if (strcmp(test, "procscan") == 0)
        rc = cmd_procscan(parse_int(argc > 2 ? argv[2] : NULL, 12));
    else if (strcmp(test, "mempressure") == 0)
        rc = cmd_mempressure(parse_int(argc > 2 ? argv[2] : NULL, 60),
                             parse_int(argc > 3 ? argv[3] : NULL, 2));
    else if (strcmp(test, "schedyield") == 0)
        rc = cmd_schedyield(parse_int(argc > 2 ? argv[2] : NULL, 4),
                            parse_int(argc > 3 ? argv[3] : NULL, 20000));
    else if (strcmp(test, "schedmutex") == 0)
        rc = cmd_schedmutex(parse_int(argc > 2 ? argv[2] : NULL, 5),
                            parse_int(argc > 3 ? argv[3] : NULL, 20000));
    else if (strcmp(test, "mixedsoak") == 0)
        rc = cmd_mixedsoak(parse_int(argc > 2 ? argv[2] : NULL, 180));
    else {
        usage(argv[0]);
        return 2;
    }
    return rc;
}
