#!/bin/bash
set -u
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
K=/home/ubuntu/kernel2; B=/home/ubuntu/k2-build; OUT=/home/ubuntu/w18
python3 -I $OUT/strip_k2.py
# swap all PASS files
awk -F'\t' '$1=="PASS"{print $5}' /home/ubuntu/w18-evidence9/gG.tsv > /tmp/pass_gG.txt
python3 -I $OUT/swp_list.py $(cat /tmp/pass_gG.txt) > $OUT/swap_gG.log 2>&1
for i in 1 2 3 4 5 6; do
  cd $K || exit 1
  make O=$B LLVM=1 -j8 bzImage > $OUT/bldg_$i.log 2>&1; r1=$?
  make O=$B LLVM=1 -j8 modules > $OUT/modg_$i.log 2>&1; r2=$?
  echo "iter=$i bz=$r1 mod=$r2" >> $OUT/integ_gG.log
  if [ $r1 -eq 0 ] && [ $r2 -eq 0 ]; then cp $OUT/bldg_$i.log $OUT/final_gG.log; echo OK > $OUT/integ_gG.done; exit 0; fi
  python3 -I - <<'PY'
import re
from pathlib import Path
log=''
for f in ['/home/ubuntu/w18/bldg_%d.log','/home/ubuntu/w18/modg_%d.log']:
    pass
import glob
for f in glob.glob('/home/ubuntu/w18/bldg_*.log')+glob.glob('/home/ubuntu/w18/modg_*.log'):
    if f.endswith('final_gG.log'): continue
    log+=Path(f).read_text(errors='replace')
targets=set(re.findall(r'\[[^\]]*?([A-Za-z0-9_./-]+)_rust\.o\] Error', log))
targets|=set(re.findall(r'undefined symbol: ([A-Za-z0-9_]+)', log) and [])
root=Path('/home/ubuntu/kernel2'); n=0
for t in targets:
    c=Path(t+'.c'); mk=root/c.parent/'Makefile'
    if not mk.is_file(): continue
    stem=c.stem; s=mk.read_text()
    s2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'_rust\.o(?![A-Za-z0-9_.-])', stem+'.o', s)
    if s2!=s: mk.write_text(s2); n+=1; print('reverted',t)
print('reverted_count',n)
PY
  rm -f /home/ubuntu/w18/bldg_*.log /home/ubuntu/w18/modg_*.log
done
echo FAILED > $OUT/integ_gG.done
