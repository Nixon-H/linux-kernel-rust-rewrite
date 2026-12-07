#!/usr/bin/env python3
"""After a gate run: drop gate lines for failures, swap C objects for PASS files.

Usage: apply_pass.py <tag> [--swap]
Reads /home/ubuntu/w18-evidence/<tag>.tsv. Removes `obj-y += <stem>.o # gate-<tag>`
lines for every entry. With --swap, PASS files get their C object replaced by the
Rust object in the owning Makefile.
"""
import re
import sys
from pathlib import Path

tag = sys.argv[1]
do_swap = "--swap" in sys.argv
root = Path("/home/ubuntu/zcode-lockdep-src")
tsv = Path("/home/ubuntu/w18-evidence") / (tag + ".tsv")

pass_files, fail_files = [], []
for line in tsv.read_text().splitlines():
    parts = line.split("\t")
    if len(parts) < 5:
        continue
    status, rs = parts[0], parts[4]
    (pass_files if status == "PASS" else fail_files).append(rs)

for rs in fail_files + ([] if do_swap else pass_files):
    mk = root / Path(rs).parent / "Makefile"
    if not mk.is_file():
        continue
    stem = Path(rs).stem
    text = mk.read_text()
    new = re.sub(r"^obj-y \+= " + re.escape(stem) + r"\.o # gate-" + re.escape(tag) + r"\n", "", text, flags=re.M)
    if new != text:
        mk.write_text(new)

swapped = 0
if do_swap:
    for rs in pass_files:
        cpath = Path(rs[:-len("_rust.rs")] + ".c")
        stem = cpath.stem
        mk = root / cpath.parent / "Makefile"
        if not mk.is_file():
            continue
        text = mk.read_text()
        text = re.sub(r"^obj-y \+= " + re.escape(stem) + r"_rust\.o # gate-" + re.escape(tag) + r"\n", "", text, flags=re.M)
        pat = re.compile(r"(?<![A-Za-z0-9_.-])" + re.escape(stem) + r"\.o(?![A-Za-z0-9_.-])")
        if pat.search(text):
            backup = mk.with_name(mk.name + ".bak-" + stem)
            if not backup.exists():
                backup.write_text(mk.read_text())
            text = pat.sub(stem + "_rust.o", text)
            swapped += 1
        mk.write_text(text)

print("pass", len(pass_files), "fail", len(fail_files), "swapped", swapped)
Path("/home/ubuntu/w18/passed_" + tag + ".txt").write_text("\n".join(pass_files) + "\n")
