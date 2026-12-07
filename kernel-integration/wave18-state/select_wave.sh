#!/bin/bash
# select_wave.sh <wave-name> <N> <IDX> <MOD>
# Writes the N smallest port-able, unported, buildable C files (partition IDX/MOD).
# Excludes: assembly-adjacent stub trees, include-only files, trace.c stubs.
set -u
W=$1; N=$2; IDX=$3; MOD=$4
cd /home/ubuntu/kernel2 || exit 1
find . -name '*_rust.rs' | sed 's|^\./||; s|_rust\.rs$|.c|' | sort > /tmp/havers_$W.txt
comm -23 /home/ubuntu/w18/buildable_c.txt /tmp/havers_$W.txt \
  | grep -vE '^(arch/x86/(entry/vdso|boot|realmode|um)|tools|scripts|samples)/' \
  | grep -vE '(^|/)trace\.c$' \
  > /tmp/unported_$W.txt
: > /tmp/portable_$W.txt
while read -r f; do
  [ -f "$f" ] || continue
  grep -q '{' "$f" 2>/dev/null || continue
  echo "$f" >> /tmp/portable_$W.txt
done < /tmp/unported_$W.txt
while read -r f; do
  stat -c "%s %n" "$f"
done < /tmp/portable_$W.txt | sort -n | cut -d' ' -f2- > /tmp/unported_sorted_$W.txt
awk -v i="$IDX" -v m="$MOD" 'NR % m == i' /tmp/unported_sorted_$W.txt | head -n "$N" > "/tmp/wave_$W.txt"
wc -l < "/tmp/wave_$W.txt"
