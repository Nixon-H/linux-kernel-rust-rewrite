#!/bin/bash
set -e
K=/home/ubuntu/kernel2
OUT=$1; shift
: > "$OUT"
for f in "$@"; do
  s=$(basename "$f" .c)
  rs=$(dirname "$f")/${s}_rust.rs
  d=$(dirname "$f")
  while [ "$d" != "." ] && [ "$d" != "/" ] && [ ! -f "$K/$d/Makefile" ]; do d=$(dirname "$d"); done
  [ -f "$K/$d/Makefile" ] || { echo "NO_MK $f"; continue; }
  rm -rf /tmp/pb /tmp/pn; mkdir -p /tmp/pb/$d /tmp/pn/$d
  sed "s/${s}_rust\.o/${s}.o/" "$K/$d/Makefile" > /tmp/pb/$d/Makefile
  cp "$K/$d/Makefile" /tmp/pn/$d/Makefile
  mkdir -p "/tmp/pn/$(dirname $rs)"
  cp "$K/$rs" "/tmp/pn/$rs" 2>/dev/null || true
  (cd /tmp && diff -u pb/$d/Makefile pn/$d/Makefile | sed -e 's|pb/|a/|' -e 's|pn/|b/|') >> "$OUT" || true
  (cd /tmp && diff -u /dev/null pn/$rs | sed -e '1s|.*|--- /dev/null|' -e "2s|.*|+++ b/$rs|") >> "$OUT" || true
done
echo "patch $(wc -l < $OUT) lines"
