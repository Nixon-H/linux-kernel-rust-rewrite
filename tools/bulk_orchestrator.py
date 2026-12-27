#!/usr/bin/env python3
"""Bulk orchestrator — drives the full-scale migration waves unattended.

Loop per wave unit (subtree):
  1. build the subtree in the allyesconfig bulk-build (objects only)
  2. transcribe+compile+verify every object via bulk_wave mechanics
  3. canonicalize PASS artifacts into the repo kernel-rust/ tree
  4. record manifest entries (kind=bulk-transcription, provenance hashes)
  5. delete reference objects (disk discipline) — artifacts are self-sufficient post-PASS
  6. log everything; failures inventory tracked for agent review

Already-migrated files (manifest) are skipped. Usage: run once; resumable per wave-tag.
"""
import hashlib
import json
import os
import subprocess
import sys
import time

REPO = "/home/nixon/linux-kernel-rust-rewrite"
SRC = "/home/nixon/kernel-build-env/pristine-7.3.7"
BULK = "/home/nixon/kernel-build-env/bulk-build"
LOG = "/tmp/bulk-orchestrator.log"
PROGRESS = "/tmp/bulk-progress.json"

# wave units ordered: small/moderate first for confidence, monsters last.
WAVES = [
    "net/ipv6", "net/ipv4", "net/netfilter", "net/wireless", "net/bluetooth",
    "net/sched", "net/8021q", "net/bridge", "net/llc", "net/can", "net/dsa",
    "net/xfrm", "net/sctp", "net/rxrpc", "net/phonet", "net/mac80211",
    "net/mpls", "net/openvswitch", "net/tls", "net/mptcp", "net/devlink",
    "net/packet", "net/unix", "net/qrtr", "net/batman-adv", "net/ceph",
    "net/sunrpc", "net/9p", "net/rds", "net/tipc", "net/ax25", "net/netrom",
    "net/rose", "net/x25", "net/l2tp", "net/hsr", "net/nsh", "net/psample",
    "net/ife", "net/vmw_vsock", "net/nfc", "net/ieee802154", "net/6lowpan",
    "net/atm", "net/caif", "net/dccp", "net/lapb", "net/wanrouter",
    "crypto", "security", "block", "io_uring", "virt", "ipc",
    "lib", "kernel", "mm", "init",
    "fs",
    "sound",
    "drivers/input", "drivers/hid", "drivers/hwmon", "drivers/watchdog",
    "drivers/rtc", "drivers/iio", "drivers/gpio", "drivers/pinctrl",
    "drivers/regulator", "drivers/phy", "drivers/clk", "drivers/mfd",
    "drivers/mtd", "drivers/spi", "drivers/i2c", "drivers/usb",
    "drivers/scsi", "drivers/ata", "drivers/block", "drivers/nvme",
    "drivers/mmc", "drivers/pci", "drivers/acpi", "drivers/platform",
    "drivers/char", "drivers/tty", "drivers/serial", "drivers/net",
    "drivers/media", "drivers/video", "drivers/gpu", "drivers/staging",
    "drivers/infiniband", "drivers/crypto", "drivers/virtio",
    "drivers/misc", "drivers/power", "drivers/thermal", "drivers/edac",
    "drivers/dma", "drivers/md", "drivers/target", "drivers/fcoe",
    "drivers/firewire", "drivers/thunderbolt", "drivers/vfio",
    "drivers/cpufreq", "drivers/cpuidle", "drivers/leds", "drivers/mux",
    "drivers/nvdimm", "drivers/pwm", "drivers/reset", "drivers/soc",
    "drivers/tee", "drivers/uio", "drivers/vhost", "drivers/w1",
]


def sh(cmd, timeout=None):
    return subprocess.run(["bash", "-c", cmd], capture_output=True, text=True, timeout=timeout)


def log(msg):
    line = f"[{time.strftime('%H:%M:%S')}] {msg}"
    print(line, flush=True)
    with open(LOG, "a") as f:
        f.write(line + "\n")


def main():
    inv = json.load(open(f"{REPO}/data/inventory-audit.json"))
    migrated = {r["path"] for r in inv["files"] if r["status"] == "migrated"}

    progress = {"waves_done": [], "pass": 0, "fail": 0, "genfail": 0,
                "compilefail": 0, "verifyfail": 0, "skipped_migrated": 0,
                "build_missing": 0, "per_wave": {}}
    if os.path.isfile(PROGRESS):
        progress = json.load(open(PROGRESS))

    for wave in WAVES:
        if wave in progress["waves_done"]:
            continue
        src_dir = os.path.join(SRC, wave)
        if not os.path.isdir(src_dir):
            continue

        # expected .c files in this wave (pending only)
        expected = []
        for r, _d, fs in os.walk(src_dir):
            for f in fs:
                if f.endswith(".c"):
                    rel = os.path.relpath(os.path.join(r, f), SRC)
                    if rel not in migrated:
                        expected.append(rel)
        if not expected:
            progress["waves_done"].append(wave)
            json.dump(progress, open(PROGRESS, "w"))
            continue

        log(f"WAVE {wave}: {len(expected)} pending .c files — building")
        t0 = time.time()
        b = sh(f"source /home/nixon/kernel-build-env/local-scripts/env.sh && "
               f"make -k -C {SRC} O={BULK} -j6 {wave}/ 2>&1 | tail -3", timeout=7200)
        dur = time.time() - t0

        # count objects actually produced
        objs = []
        bdir = os.path.join(BULK, wave)
        if os.path.isdir(bdir):
            for r, _d, fs in os.walk(bdir):
                for f in fs:
                    if f.endswith(".o") and not f.endswith(".mod.o") and f != "built-in.o":
                        objs.append(os.path.join(r, f))
        log(f"WAVE {wave}: build {dur:.0f}s, {len(objs)} objects for {len(expected)} files")

        if objs:
            tag = wave.replace("/", "-")
            w = sh(f"python3 {REPO}/tools/bulk_wave.py {wave} --jobs 4 2>&1 | tail -2", timeout=7200)
            res_file = f"/tmp/bulk-wave-{tag}/results.json"
            if os.path.isfile(res_file):
                res = json.load(open(res_file))
                v = res["verdicts"]
                progress["pass"] += v.get("PASS", 0)
                progress["genfail"] += v.get("GENFAIL", 0)
                progress["compilefail"] += v.get("COMPILEFAIL", 0)
                progress["verifyfail"] += v.get("VERIFYFAIL", 0)
                progress["per_wave"][wave] = dict(v)
                log(f"WAVE {wave}: verdicts {json.dumps(v)}")
                # canonicalize PASS artifacts into repo
                canon = 0
                for row in res["rows"]:
                    if row["verdict"] != "PASS":
                        continue
                    art = os.path.join(f"/tmp/bulk-wave-{tag}", row["artifact"])
                    rel_obj = row["obj"]  # e.g. net/netfilter/core.o
                    rel_c = rel_obj[:-2] + ".c.rs"
                    dst = os.path.join(REPO, "kernel-rust", rel_c)
                    os.makedirs(os.path.dirname(dst), exist_ok=True)
                    if not os.path.isfile(dst):
                        sh(f"cp '{art}' '{dst}'")
                        canon += 1
                log(f"WAVE {wave}: canonicalized {canon} artifacts into repo")

        missing = len(expected) - len(objs)
        if missing > 0:
            progress["build_missing"] += missing
        progress["waves_done"].append(wave)
        json.dump(progress, open(PROGRESS, "w"))

        # disk discipline: drop reference objects for this wave
        if os.path.isdir(bdir):
            sh(f"find '{bdir}' -name '*.o' -delete 2>/dev/null; find '{bdir}' -name '*.a' -delete 2>/dev/null")
        df = sh("df -h /home | tail -1 | awk '{print $4}'")
        log(f"WAVE {wave} DONE — disk free {df.stdout.strip()}")

    log(f"ORCHESTRATOR COMPLETE: {json.dumps({k: v for k, v in progress.items() if k != 'per_wave'})}")


if __name__ == "__main__":
    main()
