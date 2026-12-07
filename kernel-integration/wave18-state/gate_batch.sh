#!/bin/bash
set -u
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
SRC=/home/ubuntu/kernel2; BUILD=/home/ubuntu/k2-build; OUT=${OUT:-/home/ubuntu/w18-evidence11}
LIST=$1; TAG=$2; N=${3:-40}
mkdir -p "$OUT/logs"; cd "$SRC" || exit 1
: > "$OUT/$TAG.tsv"
# add obj-y lines for every target first
while read -r rs; do
  [ -f "$rs" ] || continue
  d=$(dirname "$rs"); s=$(basename "$rs" .rs); mk="$d/Makefile"
  [ -f "$mk" ] || continue
  grep -qxF "obj-y += $s.o" "$mk" || echo "obj-y += $s.o # gate-$TAG" >> "$mk"
done < "$LIST"
# chunk targets
rm -f /tmp/gb_chunk.*
split -l "$N" "$LIST" /tmp/gb_chunk.
for chunk in /tmp/gb_chunk.*; do
  targets=()
  while read -r rs; do
    [ -f "$rs" ] || continue
    targets+=("${rs%.rs}.o")
  done < "$chunk"
  [ ${#targets[@]} -eq 0 ] && continue
  log="$OUT/logs/chunk_$(basename $chunk).log"
  make O="$BUILD" LLVM=1 -j8 -k "${targets[@]}" > "$log" 2>&1
  while read -r rs; do
    [ -f "$rs" ] || continue
    obj="${rs%.rs}.o"
    if [ ! -f "$BUILD/${obj}" ]; then
      if grep -qF "No rule to make target" "$log" && grep -qF "$obj" "$log"; then st=NOBUILD; else st=FAIL; fi
    else st=PASS; fi
    printf '%s\t%s\n' "$st" "$rs" >> "$OUT/$TAG.tsv"
  done < "$chunk"
done
awk -F'\t' '{c[$1]++} END {for (k in c) printf "%s=%d ", k, c[k]; print ""}' "$OUT/$TAG.tsv"
echo DONE > "$OUT/$TAG.done"
