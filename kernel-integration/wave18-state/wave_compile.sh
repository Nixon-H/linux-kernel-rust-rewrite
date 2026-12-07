#!/bin/bash
set -u
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
SRC=/home/ubuntu/zcode-lockdep-src
BUILD=/home/ubuntu/zcode-wave-build
OUT=/home/ubuntu/w18-evidence/wave
mkdir -p "$OUT"
cd "$SRC" || exit 1
if [ ! -f "$BUILD/include/generated/autoconf.h" ]; then
  make O="$BUILD" LLVM=1 syncconfig > "$OUT/syncconfig.log" 2>&1
fi
: > "$OUT/compile.tsv"
while read -r rs; do
  [ -f "$rs" ] || { printf 'MISSING\t-\t-\t%s\n' "$rs" >> "$OUT/compile.tsv"; continue; }
  dir=$(dirname "$rs"); stem=$(basename "$rs" .rs); mk="$dir/Makefile"
  if [ -f "$mk" ] && ! grep -q "^obj-y += $stem.o$" "$mk"; then echo "obj-y += $stem.o" >> "$mk"; fi
  log="$OUT/$(echo "$rs" | tr '/' '_').log"
  make O="$BUILD" LLVM=1 -j8 "$dir/$stem.o" > "$log" 2>&1
  rc=$?
  errs=$(grep -cE '^error(\[|:)' "$log")
  warns=$(grep -cE '^warning(\[|:)' "$log")
  printf '%s\t%s\t%s\t%s\n' "$rc" "$errs" "$warns" "$rs" >> "$OUT/compile.tsv"
done < /home/ubuntu/w18/list.txt
echo "OK_COUNT=$(awk -F'\t' '$1==0' "$OUT/compile.tsv" | wc -l)" > "$OUT/summary.txt"
echo "FAIL_COUNT=$(awk -F'\t' '$1!=0' "$OUT/compile.tsv" | wc -l)" >> "$OUT/summary.txt"
echo DONE > "$OUT/done"
cat "$OUT/summary.txt"
