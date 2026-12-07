#!/bin/bash
# Replace C object references with the gate-U Rust objects (not append).
# Only files whose C object is referenced in an owning Makefile are integrated;
# config-disabled files are left alone rather than force-built as obj-y.
set -u
K=/home/ubuntu/kernel2c; D=/home/ubuntu/kernel2; W=/home/ubuntu/w18; S=$W/state
: > $W/gateU_replace.log
replaced=0; skipped=0; missing=0
while IFS=$'\t' read -r st rel; do
  [ "$st" = PASS ] || continue
  case "$rel" in arch/x86/boot/*) continue;; esac
  rs="${rel}"; stem="$(basename "${rel%_rust.rs}")"
  [ -f "$K/$rs" ] || cp "$D/$rs" "$K/$rs" 2>/dev/null || { missing=$((missing+1)); continue; }
  d=$(dirname "$rel"); mdir=$d
  while [ "$mdir" != "." ] && [ ! -f "$K/$mdir/Makefile" ]; do mdir=$(dirname "$mdir"); done
  mk="$K/$mdir/Makefile"; [ -f "$mk" ] || { missing=$((missing+1)); continue; }
  # drop any earlier appended gate line
  sed -i "\|^obj-y += ${stem}_rust\.o # gate-gU\$|d" "$mk"
  if grep -qE "(^|[^A-Za-z0-9_.-])${stem}\.o([^A-Za-z0-9_.-]|$)" "$mk"; then
    sed -i -E "s|(^|[^A-Za-z0-9_.-])${stem}\.o([^A-Za-z0-9_.-]|$)|\\1${stem}_rust.o\\2|g" "$mk"
    replaced=$((replaced+1)); echo "REPLACE $rel" >> $W/gateU_replace.log
  else
    skipped=$((skipped+1)); echo "SKIP $rel (no C ref)" >> $W/gateU_replace.log
  fi
done < /home/ubuntu/w18-evidence26/gU.tsv
rm -f "$S/k2c_build.fail" "$S/k2c_build.done" "$S/k2c_boot.done"
echo "replaced=$replaced skipped=$skipped missing=$missing"
