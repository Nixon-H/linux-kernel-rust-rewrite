#!/usr/bin/env python3
"""Bulk orchestrator v2 — chunked wave processing for the full-scale migration.

Per wave (subtree), per chunk (~200 files):
  1. build ONLY the chunk's objects via kbuild single-object targets (make -k -j6 a.o b.o ...)
  2. transcribe+compile+verify via bulk_wave --list
  3. canonicalize PASS artifacts into repo kernel-rust/
  4. delete chunk objects immediately — peak disk stays ~chunk-sized

Resumable: progress.json tracks done waves and done chunks within waves.
"""
import json
import os
import subprocess
import sys

SRC = "/home/nixon/kernel-build-env/pristine-7.3.7"
BULK = "/home/nixon/kernel-build-env/bulk-build"
REPO = "/home/nixon/linux-kernel-rust-rewrite"
PROGRESS = "/tmp/bulk-progress.json"
LOG = "/tmp/bulk-orchestrator.log"
CHUNK = 200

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
    "net/core", "net/ethernet", "net/key", "net/compat", "net/dns_resolver",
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


def log(msg):
    line = f"[{__import__('time').strftime('%H:%M:%S')}] {msg}"
    print(line, flush=True)
    with open(LOG, "a") as f:
        f.write(line + "\n")


def sh(cmd, timeout=None):
    return subprocess.run(["bash", "-c", cmd], capture_output=True, text=True, timeout=timeout)


def load_progress():
    if os.path.isfile(PROGRESS):
        p = json.load(open(PROGRESS))
        p.setdefault("chunks_done", {})
        p.setdefault("per_wave", {})
        p.setdefault("build_missing", 0)
        return p
    return {"waves_done": [], "chunks_done": {}, "pass": 0, "genfail": 0,
            "compilefail": 0, "verifyfail": 0, "skipped_migrated": 0,
            "build_missing": 0, "per_wave": {}}


def save_progress(p):
    json.dump(p, open(PROGRESS, "w"), indent=1)


def migrated_sources():
    m = json.load(open(f"{REPO}/data/current-verified-manifest.json"))
    out = set()
    for a in m["artifacts"]:
        sp = a.get("source_path")
        if sp:
            out.add(sp)
        ap = a.get("artifact_path", "")
        if ap.startswith("kernel-rust/") and ap.endswith(".c.rs"):
            out.add(ap[len("kernel-rust/"):-len(".rs")])
    return out


def enumerate_pending(wave, mig):
    root = os.path.join(SRC, wave)
    out = []
    for r, _d, fs in os.walk(root):
        for f in sorted(fs):
            if f.endswith(".c"):
                full = os.path.join(r, f)
                rel = os.path.relpath(full, SRC)
                if rel not in mig:
                    out.append(rel)
    return sorted(out)


def canonicalize(tag):
    cnt = 0
    adir = f"/tmp/bulk-wave-{tag}/artifacts"
    for r, _d, fs in os.walk(adir):
        for f in fs:
            if not f.endswith("_rust.rs"):
                continue
            rel = os.path.relpath(os.path.join(r, f), adir)
            c = rel[:-len("_rust.rs")] + ".c.rs"
            dst = os.path.join(REPO, "kernel-rust", c)
            if os.path.isfile(dst):
                continue
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            sh(f"cp '{os.path.join(r, f)}' '{dst}'")
            cnt += 1
    return cnt


def main():
    progress = load_progress()
    mig = migrated_sources()
    log(f"orchestrator v2 start — {len(mig)} already-migrated sources")

    for wave in WAVES:
        if wave in progress["waves_done"]:
            continue
        pending = enumerate_pending(wave, mig)
        if not pending:
            progress["waves_done"].append(wave)
            save_progress(progress)
            continue
        chunks = [pending[i:i + CHUNK] for i in range(0, len(pending), CHUNK)]
        wdone = progress["chunks_done"].get(wave, [])
        log(f"WAVE {wave}: {len(pending)} pending in {len(chunks)} chunks ({len(wdone)} done)")

        wave_verdicts = progress["per_wave"].get(wave, {})
        for ci, chunk in enumerate(chunks):
            ctag = f"{wave}#{ci}"
            if ctag in wdone:
                continue
            objtargets = [c[:-2] + ".o" for c in chunk]
            targets = " ".join(objtargets)
            listfile = f"/tmp/chunk-list-{wave.replace('/', '-')}-{ci}"
            with open(listfile, "w") as f:
                f.write("\n".join(objtargets))

            b = sh(f"source /home/nixon/kernel-build-env/local-scripts/env.sh && "
                   f"make -k -C {SRC} O={BULK} -j6 {targets} >/dev/null 2>&1", timeout=3600)
            tag = f"c-{wave.replace('/', '-')}-{ci}"
            r = sh(f"cd {REPO} && python3 tools/bulk_wave.py x x --list {listfile} --tag {tag} --jobs 4",
                   timeout=7200)
            res_file = f"/tmp/bulk-wave-{tag}/results.json"
            if os.path.isfile(res_file):
                res = json.load(open(res_file))
                for k, v in res["verdicts"].items():
                    wave_verdicts[k] = wave_verdicts.get(k, 0) + v
                    key = k.lower()
                    if key in progress:
                        progress[key] += v
                ncanon = canonicalize(tag)
                # delete chunk objects + gcov companions + dep files immediately
                for ot in objtargets:
                    base = ot[:-2]
                    sh(f"rm -f '{BULK}/{ot}' '{BULK}/{base}.gcno'")
                # composite/module leftovers + gcno sweep in the wave subtree
                wroot = wave.split('/')[0]
                sh(f"find {BULK}/{wave} -name '*.gcno' -delete 2>/dev/null")
                # clean artifact dir — canonicalized copies are in repo, results.json kept
                sh(f"rm -rf /tmp/bulk-wave-{tag}/artifacts")
                wdone.append(ctag)
                progress["chunks_done"][wave] = wdone
                progress["per_wave"][wave] = wave_verdicts
                save_progress(progress)
                dfree = sh("df -h /home | tail -1 | awk '{print $4}'").stdout.strip()
                log(f"WAVE {wave} chunk {ci+1}/{len(chunks)}: {json.dumps(res['verdicts'])} canon={ncanon} disk={dfree}")
            else:
                log(f"WAVE {wave} chunk {ci}: bulk_wave produced no results — investigate")
                break

        if len(wdone) == len(chunks):
            progress["waves_done"].append(wave)
            save_progress(progress)
            log(f"WAVE {wave} DONE {json.dumps(wave_verdicts)}")

    log("ORCHESTRATOR COMPLETE — all waves processed")


if __name__ == "__main__":
    main()
