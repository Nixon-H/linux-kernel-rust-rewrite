#!/bin/bash
# Compile individual Rust objects in the existing kernel build tree.
# The caller has already extracted the sources. Targets are given by listing
# every *_rust.rs file that is newer than /home/ubuntu/w18/stage-mark.
set -u
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
SRC=${SRC:-/home/ubuntu/zcode-lockdep-src}
BUILD=${BUILD:-/home/ubuntu/zcode-batch14-build}
OUT=${OUT:-/home/ubuntu/w18-evidence}
MARK=${MARK:-/home/ubuntu/w18/stage-mark}
mkdir -p "$OUT"
cd "$SRC" || exit 1

if [ ! -f "$BUILD/include/generated/autoconf.h" ]; then
	make O="$BUILD" LLVM=1 syncconfig > "$OUT/syncconfig.log" 2>&1
	echo "syncconfig_rc=$?"
fi

: > "$OUT/compile.tsv"
for rs in $(cat "${LIST:-/home/ubuntu/w18/list.txt}"); do
	dir=$(dirname "$rs")
	stem=$(basename "$rs" .rs)
	mk="$dir/Makefile"
	if [ -f "$mk" ] && ! grep -q "^obj-y += $stem.o" "$mk"; then
		echo "obj-y += $stem.o" >> "$mk"
	fi
	log="$OUT/$(echo "$rs" | tr '/' '_').log"
	make O="$BUILD" LLVM=1 -j8 "$dir/$stem.o" > "$log" 2>&1
	rc=$?
	errs=$(grep -cE '^error(\[|:)' "$log")
	warns=$(grep -cE '^warning(\[|:)' "$log")
	printf '%s\t%s\t%s\t%s\n' "$rc" "$errs" "$warns" "$rs" >> "$OUT/compile.tsv"
done
echo "rc errs warns file"
sort -t$'\t' -k1,1n -k2,2n "$OUT/compile.tsv"
echo DONE > "$OUT/compile-done-$RANDOM"
