#!/bin/bash
# Re-integrate gate-U compile passes into the clean tree, honestly:
# refs are injected, then the k2c build/demote loop keeps only what links.
set -u
K=/home/ubuntu/kernel2c; D=/home/ubuntu/kernel2; W=/home/ubuntu/w18; S=$W/state
n=0
while IFS=$'\t' read -r st rel; do
  [ "$st" = PASS ] || continue
  case "$rel" in arch/x86/boot/*) continue;; esac
  c="${rel%_rust.rs}.c"; d=$(dirname "$c"); s=$(basename "$c" .c)
  [ -f "$K/$rel" ] || { mkdir -p "$K/$d"; cp "$D/$rel" "$K/$rel" 2>/dev/null || continue; }
  # find owning Makefile (same dir, else walk up)
  mdir=$d
  while [ "$mdir" != "." ] && [ ! -f "$K/$mdir/Makefile" ]; do mdir=$(dirname "$mdir"); done
  mk="$K/$mdir/Makefile"; [ -f "$mk" ] || continue
  grep -q -- "${s}_rust\.o" "$mk" && continue
  echo "obj-y += ${s}_rust.o # gate-gU" >> "$mk"
  n=$((n+1))
done < /home/ubuntu/w18-evidence26/gU.tsv
echo "injected $n refs"
rm -f "$S/k2c_build.done" "$S/k2c_boot.done" "$S/k2c_build.fail"
