#!/bin/bash
set -u
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
K=/home/ubuntu/kernel2; B=/home/ubuntu/k2-build; OUT=/home/ubuntu/w18
TSV=$1; TAG=$2
python3 -I $OUT/strip_k2.py
awk -F'\t' '$1=="PASS"{print $5}' $TSV > /tmp/pass_$TAG.txt
while read -r rs; do python3 -I $OUT/swp_list.py "$rs"; done < /tmp/pass_$TAG.txt > $OUT/swap_$TAG.log 2>&1
for i in 1 2 3 4 5 6 7 8; do
  cd $K || exit 1
  make O=$B LLVM=1 -j8 bzImage > $OUT/bld_${TAG}_$i.log 2>&1; r1=$?
  make O=$B LLVM=1 -j8 modules > $OUT/mod_${TAG}_$i.log 2>&1; r2=$?
  echo "iter=$i bz=$r1 mod=$r2" >> $OUT/integ_$TAG.log
  if [ $r1 -eq 0 ] && [ $r2 -eq 0 ]; then cp $OUT/bld_${TAG}_$i.log $OUT/final_$TAG.log; echo OK > $OUT/integ_$TAG.done; exit 0; fi
  python3 -I - "$OUT/bld_${TAG}_$i.log" "$OUT/mod_${TAG}_$i.log" <<'PY'
import re,sys,subprocess
from pathlib import Path
root=Path('/home/ubuntu/kernel2'); build=Path('/home/ubuntu/k2-build')
log=Path(sys.argv[1]).read_text(errors='replace')+Path(sys.argv[2]).read_text(errors='replace')
targets=set(re.findall(r'\[[^\]]*?: ([A-Za-z0-9_./-]+)_rust\.o\] Error', log))
syms=set(re.findall(r'undefined symbol: (\w+)', log))
rev=set()
for sym in syms:
    for obj in build.rglob('*_rust.o'):
        try: out=subprocess.run(['nm',str(obj)],capture_output=True,text=True,timeout=20).stdout
        except Exception: continue
        if re.search(r'\bU '+re.escape(sym)+r'\b', out):
            rev.add(str(obj.relative_to(build))[:-2])  # strip .o
for t in targets: rev.add(t)
n=0
for t in rev:
    c=Path(t+'.c'); mk=root/c.parent/'Makefile'
    if not mk.is_file(): continue
    stem=c.stem; s=mk.read_text()
    s2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'_rust\.o(?![A-Za-z0-9_.-])', stem+'.o', s)
    if s2!=s: mk.write_text(s2); n+=1; print('reverted',t)
print('reverted_count',n)
PY
done
echo FAILED > $OUT/integ_$TAG.done
