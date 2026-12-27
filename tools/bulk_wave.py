#!/usr/bin/env python3
"""Bulk transcription wave pipeline — the scalable phase of the migration program.

Pipeline per object (mechanical, unattended):
  1. generate artifact with elf_to_rust_transcription.py from the bulk-build reference object
  2. compile artifact standalone (replicated kbuild rustc invocation, byte-identical reproduction
     proven against dev_rust.o — RUSTC_BOOTSTRAP=1, cwd=migration build)
  3. verify_artifact.py PRISTINE RUST --deep positional gate
  4. record verdict: PASS / GENFAIL / COMPILEFAIL / VERIFYFAIL(+detail)

Usage: bulk_wave.py <tree-rel-subdir> [--limit N] [--jobs J] [--tag T]
Output: /tmp/bulk-wave-<tag>/results.json; artifacts under /tmp/bulk-wave-<tag>/artifacts/
"""
import json
import os
import subprocess
import sys
import concurrent.futures as cf

REPO = "/home/nixon/linux-kernel-rust-rewrite"
BULK = "/home/nixon/kernel-build-env/bulk-build"
MBUILD = "/home/nixon/kernel-build-env/build"
GEN = f"{REPO}/tools/elf_to_rust_transcription.py"
VER = f"{REPO}/tools/verify_artifact.py"
CMD_TEMPLATE_SOURCE = f"{MBUILD}/net/core/.dev_rust.o.cmd"

ENV_PRE = "source /home/nixon/kernel-build-env/local-scripts/env.sh && export RUSTC_BOOTSTRAP=1"

_cmd_template = None


def load_cmd_template():
    global _cmd_template
    for line in open(CMD_TEMPLATE_SOURCE, errors="replace"):
        if line.startswith("savedcmd_net/core/dev_rust.o"):
            _cmd_template = line.split(" := ", 1)[1].strip()
            return
    raise SystemExit("cmd template not found")


def sh(cmd, **kw):
    return subprocess.run(["bash", "-c", cmd], capture_output=True, text=True, **kw)


def compile_cmd(artifact_src: str, out_obj: str, out_dir: str, dep: str, cname: str) -> str:
    c = _cmd_template
    c = c.replace("--out-dir net/core/", f"--out-dir {out_dir}/")
    c = c.replace("--emit=dep-info=net/core/.dev_rust.o.d", f"--emit=dep-info={dep}")
    c = c.replace("--emit=obj=net/core/dev_rust.o", f"--emit=obj={out_obj}")
    c = c.replace("/home/nixon/kernel-build-env/tree/net/core/dev_rust.rs", artifact_src)
    c = c.replace("--crate-name dev_rust", f"--crate-name {cname}")
    if "--crate-name" not in c:
        c = c.replace("rustc", f"rustc --crate-name {cname}", 1)
    return c


def process(obj_path: str, workdir: str) -> dict:
    rel = os.path.relpath(obj_path, BULK)
    base = os.path.basename(rel)[:-2]
    d = os.path.dirname(rel)
    tag = rel.replace("/", "-")[:-2]
    adir = os.path.join(workdir, "artifacts", d)
    os.makedirs(adir, exist_ok=True)
    artifact = os.path.join(adir, f"{base}_rust.rs")
    rust_obj = os.path.join(adir, f"{base}_rust.o")
    dep = os.path.join(adir, f".{base}_rust.o.d")
    row = {"obj": rel, "artifact": os.path.relpath(artifact, workdir)}
    import hashlib as _hl
    try:
        row["obj_sha256"] = _hl.sha256(open(obj_path, "rb").read()).hexdigest()
    except Exception:
        pass

    if not os.path.isfile(obj_path):
        row["verdict"] = "BUILD_MISSING"
        return row

    cname = base.replace("-", "_").replace(".", "_").replace(",", "_")
    # rustc reserves sysroot crate names — core.c/pinctrl core etc collide
    if cname in ("core", "std", "alloc", "test", "proc_macro"):
        cname = "k" + cname
    g = sh(f"{ENV_PRE} && python3 {GEN} '{obj_path}' '{artifact}' '{cname}' 2>/tmp/gen-{tag}.err", timeout=300)
    if g.returncode != 0 or not os.path.isfile(artifact) or os.path.getsize(artifact) < 50:
        row["verdict"] = "GENFAIL"
        row["error"] = (g.stderr or "")[-300:]
        return row

    # rustc --emit parses commas as emit-type separators: filenames containing
    # commas (e.g. drivers/firmware/thead,th1520-aon) corrupt dep-info/obj paths.
    # Stage compile outputs to comma-free paths and rename afterward.
    comma_stage = "," in rust_obj or "," in dep
    if comma_stage:
        rust_obj_c = rust_obj.replace(",", "_") + ".staged.o"
        dep_c = dep.replace(",", "_") + ".staged.d"
        cc = compile_cmd(artifact, rust_obj_c, adir, dep_c, cname)
    else:
        cc = compile_cmd(artifact, rust_obj, adir, dep, cname)
    c = sh(f"cd {MBUILD} && {ENV_PRE} && {cc} 2>/tmp/cc-{tag}.err", timeout=300)
    if comma_stage and os.path.isfile(rust_obj_c):
        os.replace(rust_obj_c, rust_obj)
        if os.path.isfile(dep_c):
            os.replace(dep_c, dep)
    if c.returncode != 0 or not os.path.isfile(rust_obj):
        row["verdict"] = "COMPILEFAIL"
        row["error"] = (c.stderr or open(f"/tmp/cc-{tag}.err", errors="replace").read() or "")[-300:] if os.path.isfile(f"/tmp/cc-{tag}.err") else (c.stderr or "")[-300:]
        return row

    v = sh(f"python3 {VER} '{obj_path}' '{rust_obj}' --deep", timeout=300)
    verdict_line = ""
    for line in v.stdout.splitlines():
        if line.startswith("VERDICT"):
            verdict_line = line
            break
    if "PASS" in verdict_line:
        row["verdict"] = "PASS"
        try:
            row["artifact_sha256"] = _hl.sha256(open(artifact, "rb").read()).hexdigest()
        except Exception:
            pass
    else:
        row["verdict"] = "VERIFYFAIL"
        row["error"] = verdict_line[:300] or (v.stdout or "")[-300:]
    return row


def main():
    sub = sys.argv[1]
    limit = None
    jobs = 4
    tag = sub.replace("/", "-")
    if "--limit" in sys.argv:
        limit = int(sys.argv[sys.argv.index("--limit") + 1])
    if "--jobs" in sys.argv:
        jobs = int(sys.argv[sys.argv.index("--jobs") + 1])
    if "--tag" in sys.argv:
        tag = sys.argv[sys.argv.index("--tag") + 1]

    load_cmd_template()
    workdir = f"/tmp/bulk-wave-{tag}"
    os.makedirs(workdir, exist_ok=True)

    if "--list" in sys.argv:
        listfile = sys.argv[sys.argv.index("--list") + 1]
        objs = [l.strip() for l in open(listfile) if l.strip()]
        objs = [o if o.startswith("/") else os.path.join(BULK, o) for o in objs]
    else:
        root = os.path.join(BULK, sub)
        objs = []
        for r, _d, fs in os.walk(root):
            for f in sorted(fs):
                if f.endswith(".o") and not f.endswith(".mod.o") and f != "built-in.o":
                    objs.append(os.path.join(r, f))
        objs.sort()
    if limit:
        objs = objs[:limit]
    print(f"objects found: {len(objs)}", flush=True)

    rows = []
    done = 0
    with cf.ThreadPoolExecutor(jobs) as ex:
        for row in ex.map(lambda o: process(o, workdir), objs):
            rows.append(row)
            done += 1
            if done % 10 == 0:
                passing = sum(1 for r in rows if r["verdict"] == "PASS")
                print(f"progress {done}/{len(objs)} pass={passing}", flush=True)
    verdicts = {}
    for row in rows:
        verdicts[row["verdict"]] = verdicts.get(row["verdict"], 0) + 1
    json.dump({"sub": sub, "verdicts": verdicts, "rows": rows},
              open(os.path.join(workdir, "results.json"), "w"), indent=1)
    print("verdicts:", json.dumps(verdicts), flush=True)


if __name__ == "__main__":
    main()
