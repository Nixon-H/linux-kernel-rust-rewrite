#!/bin/bash
# Targeted relink: delete only the archives of directories whose object lists
# changed (the current gate batch) plus vmlinux.a/vmlinux.o, then rebuild.
# Deleting every archive concurrently with -j builds caused AR/ordering races.
set -u
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
K=/home/ubuntu/kernel2c; B=/home/ubuntu/k2c-build; W=/home/ubuntu/w18; S=$W/state
rm -f "$B/vmlinux.a" "$B/vmlinux.o" "$B/.tmp_vmlinux"* 2>/dev/null
if [ -f "$W/gate_next_list.txt" ]; then
  python3 -I - "$W/gate_next_list.txt" "$B" <<'PY'
import sys
from pathlib import Path
lst=Path(sys.argv[1]); B=Path(sys.argv[2])
dirs=set()
for rel in lst.read_text().splitlines():
    rel=rel.strip()
    if not rel: continue
    d=Path(rel).parent
    dirs.add(d)
for d in sorted(dirs):
    for name in ('built-in.a','lib.a'):
        p=B/d/name
        if p.is_file():
            p.unlink()
PY
else
  find "$B" -name '*.a' -delete
fi
cd "$K" || exit 1
make O="$B" LLVM=1 -j6 -k bzImage > "$W/k2c_bz_relink.log" 2>&1; bz=$?
make O="$B" LLVM=1 -j6 -k modules > "$W/k2c_mod_relink.log" 2>&1; md=$?
echo "$(date -Is) relink bz=$bz mod=$md" >> "$W/k2c_relink.log"
[ $bz -eq 0 ] && [ $md -eq 0 ] && { echo done > "$S/k2c_relink.done"; }
exit $bz
