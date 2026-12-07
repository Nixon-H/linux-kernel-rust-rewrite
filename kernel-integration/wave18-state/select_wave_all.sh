#!/bin/bash
# select_wave_all.sh <wave> <N> <IDX> <MOD> [OFFSET]
# All unported C files (no buildability filter), ascending size, partitioned.
# OFFSET skips the first OFFSET files of this slice so two pool sets can share
# a slice without overlap (SubQ keys take 0..N, OpenCode pools take N..).
set -u
W=$1; N=$2; IDX=$3; MOD=$4; OFF=${5:-0}
cd /home/ubuntu/kernel2 || exit 1
find . -name '*_rust.rs' | sed 's|^\./||; s|_rust\.rs$|.c|' | sort > /tmp/havers_$W.txt
find . -name '*.c' | sed 's|^\./||' | sort > /tmp/allc_$W.txt
comm -23 /tmp/allc_$W.txt /tmp/havers_$W.txt | grep -vE "^(tools|scripts)/" > /tmp/unported_$W.txt
: > /tmp/real_$W.txt
while read -r f; do [ -f "$f" ] || continue; grep -q '{' "$f" 2>/dev/null || continue; echo "$f" >> /tmp/real_$W.txt; done < /tmp/unported_$W.txt
mv /tmp/real_$W.txt /tmp/unported_$W.txt
while read -r f; do [ -f "$f" ] && stat -c "%s %n" "$f"; done < /tmp/unported_$W.txt | sort -n | cut -d' ' -f2- > /tmp/unported_sorted_$W.txt
awk -v i="$IDX" -v m="$MOD" -v off="$OFF" 'NR % m == i { c++; if (c > off) print }' /tmp/unported_sorted_$W.txt | head -n "$N" > "/tmp/wave_$W.txt"
wc -l < "/tmp/wave_$W.txt"
