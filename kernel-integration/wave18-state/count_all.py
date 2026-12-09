import re, subprocess
from pathlib import Path
import os
D = Path(os.environ.get("KBUILD_DIR", "/home/ubuntu/k2c-build")); K = Path("/home/ubuntu/kernel2c")
members = set()
for a in D.rglob("*.a"):
    try:
        out = subprocess.run(["ar","t",str(a)],capture_output=True,text=True,timeout=60).stdout
    except Exception:
        continue
    for m in out.splitlines():
        if m.endswith("_rust.o"):
            members.add(m.replace(str(D)+"/",""))
ok=[]; empty=[]
for m in sorted(members):
    p = D/m
    if not p.is_file(): continue
    rs = m[:-2]+".rs"
    if not (K/rs).is_file(): continue
    syms = subprocess.run(["nm","-g","--defined-only",str(p)],capture_output=True,text=True).stdout
    (ok if syms.strip() else empty).append(rs)
print("archive_rust_members", len(members), "with_symbols", len(ok), "empty", len(empty))
open("/home/ubuntu/w18/verified_linked.txt","w").write("\n".join(ok)+"\n")

# Additionally record every Rust object that was built (including module
# objects linked into .ko), separately from the archive-linked gate_ok set.
built = []
for obj in D.rglob('*_rust.o'):
    try:
        syms = subprocess.run(["nm","-g","--defined-only",str(obj)],capture_output=True,text=True,timeout=20).stdout
    except Exception:
        continue
    if syms.strip():
        built.append(str(obj.relative_to(D))[:-2] + '.rs')
built = sorted(set(built))
open("/home/ubuntu/w18/verified_built.txt","w").write("\n".join(built)+"\n")
print("built_rust_objects", len(built))
