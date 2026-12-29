#!/usr/bin/env python3
"""Audit a serial log produced by tools/run_stress_qemu.sh.

Usage: audit_stress_log.py KERNEL_LOG QEMU_RC [ELAPSED_SECONDS] [RESULT_LOG]
Prints stable machine-parseable STRESS_AUDIT lines and exits nonzero when the
run is incomplete, a userspace stress verdict failed, KUnit failed, or a
kernel defect pattern appears.
"""

import re
import sys
from collections import Counter


def key_value_fields(line: str) -> dict[str, str]:
    fields: dict[str, str] = {}
    for token in line.split():
        if "=" in token:
            key, value = token.split("=", 1)
            fields[key] = value
    return fields


def main() -> int:
    if len(sys.argv) < 3 or len(sys.argv) > 5:
        print("usage: audit_stress_log.py KERNEL_LOG QEMU_RC [ELAPSED_SECONDS] [RESULT_LOG]", file=sys.stderr)
        return 2

    path = sys.argv[1]
    qemu_rc = int(sys.argv[2])
    elapsed = sys.argv[3] if len(sys.argv) >= 4 else "unknown"
    result_path = sys.argv[4] if len(sys.argv) == 5 else path
    raw = open(path, "rb").read().decode("utf-8", "replace").replace("\r", "")
    lines = raw.splitlines()
    try:
        stress_raw = open(result_path, "rb").read().decode("utf-8", "replace").replace("\r", "")
    except OSError:
        stress_raw = ""
    stress_lines = stress_raw.splitlines()

    pass_matches = re.findall(r"\bSTRESS_PASS\s+(\S+)", stress_raw)
    fail_matches = re.findall(r"\bSTRESS_FAIL\s+(\S+)", stress_raw)
    skip_matches = re.findall(r"\bSTRESS_SKIP\s+(\S+)", stress_raw)
    begin_matches = re.findall(r"\bSTRESS_BEGIN\s+(\S+)", stress_raw)
    pass_counter = Counter(pass_matches)
    fail_counter = Counter(fail_matches)

    complete = None
    mode = "unknown"
    battery_failures = None
    battery_tests = None
    for line in stress_lines:
        if "STRESS_BATTERY_COMPLETE" in line:
            fields = key_value_fields(line)
            complete = line
            battery_tests = fields.get("tests")
            battery_failures = fields.get("failures")
            mode = fields.get("mode", mode)

    activated_cpus = 0
    for line in lines:
        match = re.search(r"Total of (\d+) processors activated", line)
        if match:
            activated_cpus = max(activated_cpus, int(match.group(1)))

    cpureport: dict[str, str] = {}
    for line in stress_lines:
        if "STRESS_PASS cpureport" in line:
            cpureport = key_value_fields(line)

    totals = re.findall(r"# Totals: pass:(\d+) fail:(\d+) skip:(\d+) total:(\d+)", raw)
    suites = []
    for line in lines:
        match = re.match(r"^ok (\d+) (\S+)\s*$", line)
        if match:
            suites.append((int(match.group(1)), match.group(2)))
    kunit_pass = sum(int(x[0]) for x in totals)
    kunit_fail = sum(int(x[1]) for x in totals)
    kunit_skip = sum(int(x[2]) for x in totals)
    kunit_total = sum(int(x[3]) for x in totals)

    patterns = {
        "kernel_panic": "Kernel panic",
        "bug": "BUG:",
        "warning": "WARNING:",
        "oops": "Oops",
        "kunit_not_ok": "not ok",
        "call_trace": "Call Trace",
        "rip": "RIP:",
        "general_protection": "general protection",
        "rcu_stall": "RCU CPU stall",
        "hung_task": "hung task",
        "soft_lockup": "soft lockup",
        "hard_lockup": "hard lockup",
        "null_pointer": "NULL pointer",
        "unable_to_handle": "unable to handle",
        "oom": "Out of memory",
        "oom_kill": "oom-kill",
        "memory_corruption": "corruption",
    }
    pattern_counts = {
        name: sum(1 for line in lines if needle in line)
        for name, needle in patterns.items()
    }
    kernel_anomalies = sum(pattern_counts.values())

    initramfs_alive = stress_raw.count("STRESS_INITRAMFS_ALIVE")
    battery_complete = 1 if complete is not None else 0
    clean_shutdown = 1 if qemu_rc == 0 else 0
    failure_free_userspace = not fail_counter and battery_failures == "0"
    hard_fail = (
        initramfs_alive != 1
        or not battery_complete
        or not failure_free_userspace
        or kernel_anomalies != 0
        or kunit_fail != 0
        # A timeout after a complete battery is recorded as an unclean harness
        # shutdown but does not invalidate the completed workload evidence.
        or (qemu_rc != 0 and not battery_complete)
    )
    status = "FAIL" if hard_fail else "PASS"

    audit_fields = {
        "status": status,
        "qemu_rc": qemu_rc,
        "elapsed_seconds": elapsed,
        "mode": mode,
        "tests_started": len(begin_matches),
        "stress_pass_lines": len(pass_matches),
        "stress_fail_lines": len(fail_matches),
        "stress_skip_lines": len(skip_matches),
        "unique_passed_tests": len(pass_counter),
        "unique_failed_tests": len(fail_counter),
        "battery_complete": battery_complete,
        "battery_tests": battery_tests if battery_tests is not None else "unknown",
        "battery_failures": battery_failures if battery_failures is not None else "unknown",
        "initramfs_alive": initramfs_alive,
        "activated_cpus": activated_cpus,
        "cpureport_affinity": cpureport.get("affinity_cpus", "unknown"),
        "cpureport_sysconf": cpureport.get("sysconf_cpus", "unknown"),
        "cpureport_sysfs_online": cpureport.get("sysfs_online", "unknown"),
        "clean_shutdown": clean_shutdown,
        "kernel_anomaly_lines": kernel_anomalies,
    }
    print("STRESS_AUDIT " + " ".join(f"{key}={value}" for key, value in audit_fields.items()))
    print(
        "STRESS_AUDIT_KUNIT "
        f"top_level_ok_suites={len(suites)} pass={kunit_pass} fail={kunit_fail} "
        f"skip={kunit_skip} total={kunit_total}"
    )
    print(
        "STRESS_AUDIT_KERNEL_PATTERNS "
        + " ".join(f"{key}:{value}" for key, value in pattern_counts.items())
    )
    if fail_counter:
        print(
            "STRESS_AUDIT_FAILED_TESTS "
            + " ".join(f"{name}:{count}" for name, count in sorted(fail_counter.items()))
        )
    return 1 if hard_fail else 0


if __name__ == "__main__":
    sys.exit(main())
