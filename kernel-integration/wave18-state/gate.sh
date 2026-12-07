#!/bin/bash
# Per-object Rust compile gate.
# Usage: gate.sh <listfile> <tag>
# Writes <OUT>/<tag>.tsv with: PASS|FAIL|NOBUILD  rc  errs  warns  path
set -u
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
SRC=${SRC:-/home/ubuntu/zcode-lockdep-src}
BUILD=${BUILD:-/home/ubuntu/zcode-wave-build}
OUT=${OUT:-/home/ubuntu/w18-evidence}
LIST=$1; TAG=$2
mkdir -p "$OUT/logs"; cd "$SRC" || exit 1
: > "$OUT/$TAG.tsv"
while read -r rs; do
	[ -n "$rs" ] || continue
	if [ ! -f "$rs" ]; then
		printf 'MISSING\t-\t-\t-\t%s\n' "$rs" >> "$OUT/$TAG.tsv"; continue
	fi
	dir=$(dirname "$rs"); stem=$(basename "$rs" .rs); mk="$dir/Makefile"
	if [ -f "$mk" ] && ! grep -qxF "obj-y += $stem.o" "$mk"; then
		echo "obj-y += $stem.o # gate-$TAG" >> "$mk"
	fi
	log="$OUT/logs/${TAG}_$(echo "$rs" | tr '/' '_').log"
	make O="$BUILD" LLVM=1 -j8 "$dir/$stem.o" > "$log" 2>&1
	rc=$?
	errs=$(grep -cE '^error(\[|:)' "$log")
	warns=$(grep -cE '^warning(\[|:)' "$log")
	if grep -q 'No rule to make target' "$log"; then status=NOBUILD
	elif [ "$rc" -eq 0 ]; then status=PASS
	else status=FAIL; fi
	printf '%s\t%s\t%s\t%s\t%s\n' "$status" "$rc" "$errs" "$warns" "$rs" >> "$OUT/$TAG.tsv"
done < "$LIST"
awk -F'\t' '{c[$1]++} END {for (k in c) printf "%s=%d ", k, c[k]; print ""}' "$OUT/$TAG.tsv"
echo DONE > "$OUT/$TAG.done"
