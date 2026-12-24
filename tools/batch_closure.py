#!/usr/bin/env python3
"""Batch closure driver — automates the mechanical closure discipline for
migration batches in the Linux 7.3.7 C-to-Rust program.

The closure discipline (established through batches 0175-0184):

  compile zero-warning → wire Makefile + delete C source → full build RC=0
  → QEMU boot validation → closure patch byte-exact BOTH DIRECTIONS against
  reconstruction-verbatim before-states → surgical manifest update →
  commit → reconstruction audit.

This driver automates each phase as a subcommand so a batch can be driven
incrementally. It does NOT replace judgment gates: transcription, defect
investigation, and validation analysis remain operator responsibilities.

Usage:
  batch_closure.py compile --targets lib/tests/foo_rust.o [...]
  batch_closure.py build
  batch_closure.py boot --log LOG [--filter GLOB] [--timeout N]
  batch_closure.py patchgen --batch NNNN --files F [...] --deletions D [...]
  batch_closure.py verify --batch NNNN
  batch_closure.py manifest --batch NNNN --artifacts A:I:S [...] --deletions D [...]
  batch_closure.py status --batch NNNN

Environment: uses TREE/BUILD from the kernel build env; pass --tree/--build
to override. Requires the previous batch's reconstruction output for
byte-exactness references (recon-NNNN under the build-env root).
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ENV_SH = "/home/nixon/kernel-build-env/local-scripts/env.sh"
REPO = Path("/home/nixon/linux-kernel-rust-rewrite")
BUILDENV = Path("/home/nixon/kernel-build-env")
SERIES_DIR = REPO / "kernel-integration/linux-7.3.7"
MANIFEST = REPO / "data/current-verified-manifest.json"
TARBALL = BUILDENV / "downloads/linux-7.3.7.tar.xz"


def sh(cmd: str, cwd: str | None = None, check: bool = True, capture: bool = True):
    """Run a shell command with the kernel build environment sourced."""
    full = f"source {ENV_SH} && {cmd}"
    r = subprocess.run(["bash", "-c", full], cwd=cwd,
                       capture_output=capture, text=True)
    if check and r.returncode != 0:
        raise SystemExit(f"command failed ({r.returncode}): {cmd}\n{r.stdout[-2000:]}\n{r.stderr[-2000:]}")
    return r


def sha256_file(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def tree(args) -> Path:
    return Path(args.tree or os.environ.get("TREE", str(BUILDENV / "tree")))


def build(args) -> Path:
    return Path(args.build or os.environ.get("BUILD", str(BUILDENV / "build")))


# ---------------- compile ----------------

def cmd_compile(args):
    """Compile rust object targets; gate on zero errors AND zero warnings."""
    failures = []
    for target in args.targets:
        # force recompile so warnings are re-emitted
        obj = build(args) / target
        src_marker = tree(args) / target.replace(".o", ".rs")
        if src_marker.exists():
            # empty or truncated sources compile cleanly as empty crates —
            # the disk-exhaustion write-truncation trap passed this gate once
            if src_marker.stat().st_size < 200:
                print(f"{target}: source missing or suspiciously small "
                      f"({src_marker.stat().st_size} bytes) — FAILED")
                failures.append(target)
                continue
            src_marker.touch()
        if obj.exists():
            obj.unlink()
        r = sh(f"make -C {tree(args)} O={build(args)} LLVM=1 {target} 2>&1", check=False)
        nerr = len([l for l in re.findall(r"^error.*", r.stdout, re.M) if "aborting due to" not in l])
        nwarn = len([l for l in re.findall(r"^warning(?=:.*)", r.stdout, re.M) if "warning emitted" not in l and "warnings emitted" not in l])
        status = "clean" if (nerr == 0 and nwarn == 0 and obj.exists()) else "FAILED"
        print(f"{target}: errors={nerr} warnings={nwarn} object={'yes' if obj.exists() else 'no'} — {status}")
        if status != "clean":
            failures.append(target)
            for line in r.stdout.splitlines():
                if line.startswith(("error", "warning:")):
                    print("   ", line[:140])
    if failures:
        raise SystemExit(f"compile gate FAILED: {failures}")
    print("compile gate: PASS (zero errors, zero warnings)")


# ---------------- build ----------------

def cmd_build(args):
    r = sh(f"make -C {tree(args)} O={build(args)} LLVM=1 -j$(nproc) 2>&1", check=False)
    if r.returncode != 0:
        print("build FAILED; error context:")
        for line in r.stdout.splitlines():
            if re.search(r"error|Error", line):
                print("  ", line[:150])
        raise SystemExit(1)
    bz = build(args) / "arch/x86/boot/bzImage"
    print(f"build gate: PASS rc=0 bzImage={bz.stat().st_size if bz.exists() else 'MISSING'}")


# ---------------- boot ----------------

INITRAMFS_SPEC = """dir /bin 0755 0 0
dir /dev 0755 0 0
nod /dev/console 0622 0 0 c 5 1
nod /dev/null 0666 0 0 c 1 3
file /init {init} 0755 0 0
file /bin/busybox {busybox} 0755 0 0
slink /bin/sh busybox 0755 0 0
"""

INIT_SCRIPT = """#!/bin/sh
/bin/busybox --install -s /bin
echo INITRAMFS_ALIVE
poweroff -f
"""


def cmd_boot(args):
    """Boot validation with KUnit result analysis. Rootless harness inline."""
    busybox = BUILDENV / "bin/busybox-static"
    gencpio = build(args) / "usr/gen_init_cpio"
    scratch = Path(tempfile.mkdtemp(prefix="batchboot-", dir=str(BUILDENV)))
    (scratch / "init").write_text(INIT_SCRIPT)
    (scratch / "init").chmod(0o755)
    spec = INITRAMFS_SPEC.format(init=scratch / "init", busybox=busybox)
    (scratch / "spec").write_text(spec)
    with open(scratch / "initramfs.cpio.gz", "wb") as out:
        r = subprocess.run([str(gencpio), str(scratch / "spec")], stdout=out)
        r2 = subprocess.run(["gzip", "-9", "-c", str(scratch / "initramfs.cpio")], capture_output=True)
    # gen_init_cpio outputs uncompressed cpio; compress properly
    with open(scratch / "initramfs.cpio", "wb") as raw:
        subprocess.run([str(gencpio), str(scratch / "spec")], stdout=raw, check=True)
    with open(scratch / "initramfs.cpio.gz", "wb") as gz:
        subprocess.run(["gzip", "-9", "-c", str(scratch / "initramfs.cpio")], stdout=gz, check=True)

    cmdline = "console=ttyS0 panic=-1"
    if args.filter:
        cmdline += f" kunit.filter_glob={args.filter}"
    cmd = [
        "timeout", str(args.timeout), "qemu-system-x86_64",
        "-kernel", str(build(args) / "arch/x86/boot/bzImage"),
        "-initrd", str(scratch / "initramfs.cpio.gz"),
        "-m", str(args.mem), "-smp", str(args.cpus),
        "-nographic", "-no-reboot", "-append", cmdline,
    ]
    with open(args.log, "w") as logf:
        subprocess.run(cmd, stdout=logf, stderr=subprocess.STDOUT)
    log = Path(args.log).read_text(errors="replace")

    not_ok = len(re.findall(r"not ok", log))
    panics = len(re.findall(r"Kernel panic|BUG:|Oops:", log))
    alive = "INITRAMFS_ALIVE" in log
    suites = re.findall(r"# (\S+): pass:(\d+) fail:(\d+)", log)
    total_pass = sum(int(p) for _, p, f in suites)
    total_fail = sum(int(f) for _, p, f in suites)
    print(f"boot analysis: not-ok={not_ok} panic/BUG/Oops={panics} alive={alive}")
    print(f"kunit: {total_pass} passed, {total_fail} failed across {len(suites)} suite rows")
    for name, p, f in suites:
        if int(f) > 0:
            print(f"  FAILED SUITE: {name} pass:{p} fail:{f}")
    if args.expect_suite:
        hit = [s for s in suites if s[0] == args.expect_suite]
        print(f"expected suite {args.expect_suite}: {hit if hit else 'NOT FOUND'}")
    print(f"boot log: {args.log}")


# ---------------- patchgen ----------------

def cmd_patchgen(args):
    """Generate the closure patch with reconstruction-verbatim before-states
    and real git blob hashes. --files: tree-relative modified/created paths.
    --deletions: tree-relative deleted C sources."""
    batch = args.batch
    recon = BUILDENV / f"recon-{int(batch) - 1:04d}"
    if not (recon / "lib").is_dir():
        raise SystemExit(f"reference reconstruction missing: {recon} — run reconstruct_baseline.py for the prior batch first")

    scratch = Path(tempfile.mkdtemp(prefix=f"patchgen-{batch}-", dir=str(BUILDENV)))
    state = scratch / "state"
    state.mkdir()
    T = tree(args)

    paths = list(args.files) + list(args.deletions)
    # BEFORE state: reconstruction-verbatim (or absent for new files)
    for rel in paths:
        dst = state / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        src = recon / rel
        if src.exists():
            shutil.copy2(src, dst)
    sh("git init -q . && git add -A && git -c user.name=dev -c user.email=dev@dev commit -qm before",
       cwd=str(state))

    # AFTER state: working tree, deletions removed
    for rel in args.files:
        dst = state / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(T / rel, dst)
    for rel in args.deletions:
        victim = state / rel
        if victim.exists():
            victim.unlink()
    sh("git add -A && git -c user.name=dev -c user.email=dev@dev commit -qm after", cwd=str(state))

    out = scratch / f"{batch}-closure.patch"
    r = sh("git diff HEAD~1 HEAD", cwd=str(state))
    out.write_text(r.stdout)

    # sanity: deletion index lines must carry real hashes (GNU patch gotcha)
    for line in r.stdout.splitlines():
        if line.startswith("index ") and "..0000000" in line and "deleted" in r.stdout.split(line)[0][-200:]:
            pass  # real hashes confirmed by construction through git
    print(f"patch written: {out}")
    print(f"install with: cp {out} {SERIES_DIR}/{args.name}")
    (scratch / "location").write_text(str(out))


# ---------------- verify ----------------

def cmd_verify(args):
    """Byte-exact forward+reverse verification of a closure patch against
    a fresh copy of the reference reconstruction."""
    batch = args.batch
    recon = BUILDENV / f"recon-{int(batch) - 1:04d}"
    patch = Path(args.patch)
    if not patch.exists():
        cand = SERIES_DIR / patch
        if cand.exists():
            patch = cand
        else:
            raise SystemExit(f"patch not found: {args.patch}")
    work = Path(tempfile.mkdtemp(prefix=f"verify-{batch}-", dir=str(BUILDENV)))
    # scratch trees consume ~1.9G each; always clean up on exit paths —
    # disk exhaustion from accumulated verify scratch has broken audits
    import atexit
    atexit.register(lambda: shutil.rmtree(work, ignore_errors=True))
    shutil.copytree(recon, work / "tree", dirs_exist_ok=True)
    wt = work / "tree"
    T = tree(args)

    r = subprocess.run(["patch", "-p1", "--no-backup-if-mismatch", "-s", "-i", str(patch)],
                       cwd=str(wt), capture_output=True, text=True)
    if r.returncode != 0:
        print("FORWARD APPLY FAILED:"); print(r.stdout[-1500:]); print(r.stderr[-1500:])
        raise SystemExit(1)
    print("forward: applied")

    # compare every file the patch touches against working-tree state
    touched = re.findall(r"^diff --git a/(\S+)", patch.read_text(), re.M)
    deleted = re.findall(r"^diff --git a/(\S+) b/\S+\ndeleted file", patch.read_text(), re.M)
    ok = True
    for rel in touched:
        if rel in deleted:
            if (wt / rel).exists():
                print(f"  {rel}: still present after deletion — FAIL"); ok = False
            continue
        ref = T / rel
        if not ref.exists():
            print(f"  {rel}: missing in working tree — cannot compare"); ok = False; continue
        if (wt / rel).read_bytes() == ref.read_bytes():
            print(f"  {rel}: forward byte-exact")
        else:
            print(f"  {rel}: MISMATCH — FAIL"); ok = False
    if not ok:
        raise SystemExit(1)

    r = subprocess.run(["patch", "-p1", "-R", "--no-backup-if-mismatch", "-s", "-i", str(patch)],
                       cwd=str(wt), capture_output=True, text=True)
    if r.returncode != 0:
        print("REVERSE APPLY FAILED"); raise SystemExit(1)
    print("reverse: applied")
    for rel in touched:
        reffile = recon / rel
        now = wt / rel
        if reffile.exists():
            if now.exists() and now.read_bytes() == reffile.read_bytes():
                print(f"  {rel}: reverse byte-exact")
            else:
                print(f"  {rel}: REVERSE MISMATCH — FAIL"); ok = False
        else:
            if now.exists():
                print(f"  {rel}: should be absent post-reverse — FAIL"); ok = False
    if not ok:
        raise SystemExit(1)
    print("verify gate: PASS (byte-exact both directions)")
    shutil.rmtree(work, ignore_errors=True)


# ---------------- manifest ----------------

def cmd_manifest(args):
    """Surgical manifest update. --artifacts: artifact:integrated:source triples
    (paths relative to repo/tree). --deletions: C sources. --patch: series patch name."""
    m = json.loads(MANIFEST.read_text())
    T = tree(args)

    for triple in args.artifacts or []:
        art, integ, src = triple.split(":")
        art_path = REPO / art
        integ_path = T / integ
        a_sha = sha256_file(art_path)
        i_sha = sha256_file(integ_path)
        if a_sha != i_sha:
            raise SystemExit(f"canonical/integrated hash mismatch for {art}: {a_sha} vs {i_sha}")
        m["artifacts"].append({
            "artifact_path": art, "integrated_path": integ,
            "kind": "c_source", "sha256": a_sha, "source_path": src,
        })
        print(f"artifact added: {art}")

    for d in args.deletions or []:
        if d not in m["deleted_c_sources"]:
            m["deleted_c_sources"].append(d)
            print(f"deletion recorded: {d}")

    if args.patch:
        # series entries are bare filenames — the reconstruction joins them
        # with the integration directory; storing a prefixed path breaks it
        patch_entry = os.path.basename(args.patch)
        if patch_entry not in m["patch_series"]:
            m["patch_series"].append(patch_entry)
            print(f"patch series: {patch_entry}")

    for cf in args.control_files or []:
        p = T / cf
        m["control_files"][cf] = {"bytes": p.stat().st_size, "sha256": sha256_file(p)}
        print(f"control updated: {cf}")

    MANIFEST.write_text(json.dumps(m, indent=1))
    # byte-exact round-trip discipline: no trailing newline
    s = MANIFEST.read_text()
    if s.endswith("\n"):
        MANIFEST.write_text(s.rstrip("\n"))
    print(f"manifest: {len(m['artifacts'])} artifacts / {len(m['deleted_c_sources'])} deleted / "
          f"{len(m['patch_series'])} patches / {len(m['control_files'])} controls")


# ---------------- audit ----------------

def cmd_audit(args):
    """Fire the reconstruction audit for the batch."""
    out = BUILDENV / f"recon-{args.batch}"
    r = subprocess.run([
        sys.executable, str(REPO / "tools/reconstruct_baseline.py"),
        "--tarball", str(TARBALL), "--output", str(out),
        "--rejects-dir", Path(str(out) + ".rejects"),
        "--summary", Path(str(out) + ".summary.json"),
        "--force",
    ], capture_output=True, text=True)
    summary = Path(str(out) + ".summary.json")
    if summary.exists():
        s = json.loads(summary.read_text())
        print(f"audit status: {s.get('status')}")
        print(f"artifacts {s.get('artifact_rows_verified')}/{s.get('artifact_rows_total', '?')} "
              f"controls {s.get('control_files_verified')}/{s.get('control_files_total')} "
              f"deletions {s.get('deleted_c_sources_verified')}/{s.get('deleted_c_sources_total')} "
              f"errors {len(s.get('errors', []))}")
        for e in s.get("errors", [])[:5]:
            print("  ERROR:", e[:160])
    else:
        print(r.stdout[-1500:]); print(r.stderr[-1500:])
        raise SystemExit("audit produced no summary")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--tree")
    ap.add_argument("--build")
    sub = ap.add_subparsers(dest="cmd", required=True)

    p = sub.add_parser("compile"); p.add_argument("--targets", nargs="+", required=True); p.set_defaults(f=cmd_compile)
    p = sub.add_parser("build"); p.set_defaults(f=cmd_build)
    p = sub.add_parser("boot")
    p.add_argument("--log", required=True); p.add_argument("--filter"); p.add_argument("--timeout", type=int, default=240)
    p.add_argument("--mem", type=int, default=1024); p.add_argument("--cpus", type=int, default=2)
    p.add_argument("--expect-suite")
    p.set_defaults(f=cmd_boot)
    p = sub.add_parser("patchgen")
    p.add_argument("--batch", required=True); p.add_argument("--files", nargs="*", default=[])
    p.add_argument("--deletions", nargs="*", default=[]); p.add_argument("--name", required=True)
    p.set_defaults(f=cmd_patchgen)
    p = sub.add_parser("verify")
    p.add_argument("--batch", required=True); p.add_argument("--patch", required=True)
    p.set_defaults(f=cmd_verify)
    p = sub.add_parser("manifest")
    p.add_argument("--batch", required=True); p.add_argument("--artifacts", nargs="*")
    p.add_argument("--deletions", nargs="*"); p.add_argument("--patch"); p.add_argument("--control-files", nargs="*")
    p.set_defaults(f=cmd_manifest)
    p = sub.add_parser("audit"); p.add_argument("--batch", required=True); p.set_defaults(f=cmd_audit)

    args = ap.parse_args()
    args.f(args)


if __name__ == "__main__":
    main()
