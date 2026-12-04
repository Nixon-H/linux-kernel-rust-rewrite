#!/usr/bin/env python3
"""Collect and classify the public syzbot upstream bug inventory.

The dashboard exposes a free JSON index at `https://syzkaller.appspot.com/upstream?json=1`.
This collector uses only the Python standard library and stores the raw public links rather than
copying large report bodies.
"""

from __future__ import annotations

import argparse
import json
import re
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

DASHBOARD = "https://syzkaller.appspot.com"
CATEGORIES = [
    ("data_race", ("KCSAN: data-race", "data race")),
    ("use_after_free", ("use-after-free", "KASAN: use-after-free")),
    ("out_of_bounds", ("out-of-bounds", "OOB", "slab-out-of-bounds")),
    ("memory_leak", ("memory leak", "KMSAN: memory-leak")),
    ("uninitialised_memory", ("uninit", "KMSAN")),
    ("deadlock", ("deadlock", "hung task", "lockup")),
    ("null_dereference", ("null-ptr-deref", "NULL pointer", "general protection fault")),
    ("kernel_panic", ("kernel panic", "BUG:", "WARNING:", "assertion failure")),
    ("resource_exhaustion", ("memory allocation failure", "rcu_sched stall", "watchdog")),
    ("filesystem", ("filesystem corruption", "fs/")),
    ("networking", ("net/", "tcp", "udp", "ipv4", "ipv6", "sctp", "xfrm")),
]


def classify(title: str) -> str:
    lowered = title.lower()
    for category, needles in CATEGORIES:
        if any(needle.lower() in lowered for needle in needles):
            return category
    return "uncategorised"


def infer_subsystem(title: str) -> str:
    match = re.search(r"\b(?:in|at)\s+([A-Za-z0-9_./+-]+)", title)
    if match:
        token = match.group(1).strip("()[]")
        if "/" in token:
            return token.split("/", 1)[0]
    lowered = title.lower()
    keyword_map = {
        "fs": ("btrfs", "ext4", "xfs", "jffs2", "ntfs", "nfs", "fuse", "overlayfs", "fsnotify", "inode"),
        "net": ("tcp", "udp", "ipv4", "ipv6", "sctp", "xfrm", "netfilter", "napi", "socket", "ieee802154"),
        "security": ("selinux", "apparmor", "seccomp", "landlock", "keyctl"),
        "mm": ("mmap", "mfill", "kasan", "kmsan", "slab", "page_", "hugepage", "oom"),
        "drivers": ("usb", "hid", "pci", "nvme", "drm", "i2c", "spi", "tty", "input", "bluetooth"),
        "io_uring": ("io_uring",),
        "kernel": ("sched", "workqueue", "timer", "irq", "rcu", "kthread"),
    }
    for subsystem, needles in keyword_map.items():
        if any(needle in lowered for needle in needles):
            return subsystem
    for subsystem in ("net", "fs", "mm", "drivers", "kernel", "io_uring", "security"):
        if f"{subsystem}/" in title or lowered.startswith(subsystem):
            return subsystem
    return "unknown"


def collect(namespace: str) -> dict:
    url = f"{DASHBOARD}/{namespace}?json=1"
    request = urllib.request.Request(url, headers={"User-Agent": "linux-rust-research/0.1"})
    with urllib.request.urlopen(request, timeout=60) as response:
        payload = json.load(response)
    bugs = []
    for item in payload.get("Bugs", []):
        title = item.get("title", "")
        link = item.get("link", "")
        bugs.append(
            {
                "source": "syzbot",
                "inventory": "outstanding_defect",
                "status": "reported-open",
                "title": title,
                "category": classify(title),
                "subsystem": infer_subsystem(title),
                "url": DASHBOARD + link if link.startswith("/") else link,
            }
        )
    return {
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "namespace": namespace,
        "source_url": url,
        "bug_count": len(bugs),
        "bugs": bugs,
    }


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--namespace", default="upstream")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    data = collect(args.namespace)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
