#!/bin/bash
set -u
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
K=/home/ubuntu/kernel2; B=/home/ubuntu/k2-build; OUT=/home/ubuntu/w18
TSV=/home/ubuntu/w18-evidence21/gR.tsv
for i in 1 2 3 4 5 6 7 8; do
  python3 -I /home/ubuntu/w18/strip_k2.py >/dev/null 2>&1
  cd "$K" || exit 1
  make O=$B LLVM=1 -j8 bzImage > $OUT/arr_$i.log 2>&1; r1=$?
  make O=$B LLVM=1 -j8 modules > $OUT/arrm_$i.log 2>&1; r2=$?
  echo "iter=$i bz=$r1 mod=$r2" >> $OUT/autorevertR.log
  if [ $r1 -eq 0 ] && [ $r2 -eq 0 ]; then echo OK > $OUT/autorevertR-done; exit 0; fi
  python3 -I - "$OUT/arr_$i.log" "$OUT/arrm_$i.log" <<'PY'
import re,sys,subprocess
from pathlib import Path
build=Path('/home/ubuntu/k2-build'); root=Path('/home/ubuntu/kernel2')
log=Path(sys.argv[1]).read_text(errors='replace')+Path(sys.argv[2]).read_text(errors='replace')
syms=set(re.findall(r'undefined symbol: (\w+)', log))
syms|=set(re.findall(r'\[[^\]]*?: ([A-Za-z0-9_./-]+)_rust\.o\] Error', log) and [])
bad=set()
# compile-failure targets
for t in re.findall(r'\[[^\]]*?: ([A-Za-z0-9_./-]+)_rust\.o\] Error', log):
    bad.add(t+'.c')
# undefined-symbol owners
for sym in syms:
    for obj in build.rglob('*_rust.o'):
        try: out=subprocess.run(['nm',str(obj)],capture_output=True,text=True,timeout=20).stdout
        except Exception: continue
        if re.search(r'\bU '+re.escape(sym)+r'\b', out):
            rel=str(obj.relative_to(build))[:-2]  # strip .o -> path (o was _rust)
            # obj name ends _rust.o; strip .o leaves path_rust
            bad.add(rel[:-5]+'.c' if rel.endswith('_rust') else rel+'.c')
print('\n'.join(sorted(bad)))
Path('/tmp/bad_this_iter.txt').write_text('\n'.join(sorted(bad))+'\n')
PY
  [ -s /tmp/bad_this_iter.txt ] || { echo "no culprits found" >> $OUT/autorevertR.log; echo FAILED > $OUT/autorevertR-done; exit 2; }
  while read -r c; do
    stem=$(basename "$c" .c)
    python3 -I - "$c" "$stem" <<'PY'
import re,sys
from pathlib import Path
root=Path('/home/ubuntu/kernel2'); c=Path(sys.argv[1]); stem=sys.argv[2]
d=c.parent
while str(d)!='.' and not (root/d/'Makefile').is_file(): d=d.parent
mk=root/d/'Makefile'
if not mk.is_file(): sys.exit()
t=mk.read_text(); t2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'_rust\.o(?![A-Za-z0-9_.-])', stem+'.o', t)
if t2!=t: mk.write_text(t2)
PY
    grep -v -F "${c%.c}_rust.rs" "$TSV" > /tmp/tsv.tmp && mv /tmp/tsv.tmp "$TSV"
  done < /tmp/bad_this_iter.txt
done
echo FAILED > $OUT/autorevertR-done
