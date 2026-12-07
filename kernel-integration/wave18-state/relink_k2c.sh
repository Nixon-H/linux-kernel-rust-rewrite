#!/bin/bash
# kbuild does not treat Makefile edits as rebuild triggers, so an integration
# that only changes obj-y/lib-y lists can leave stale archives. Delete all
# archives, rebuild, and the link now reflects the current object lists.
set -u
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
K=/home/ubuntu/kernel2c; B=/home/ubuntu/k2c-build; W=/home/ubuntu/w18; S=$W/state
find "$B" -name '*.a' -delete
cd "$K" || exit 1
make O="$B" LLVM=1 -j8 -k bzImage > "$W/k2c_bz_relink.log" 2>&1; bz=$?
make O="$B" LLVM=1 -j8 -k modules > "$W/k2c_mod_relink.log" 2>&1; md=$?
echo "$(date -Is) relink bz=$bz mod=$md" >> "$W/k2c_relink.log"
[ $bz -eq 0 ] && [ $md -eq 0 ] && { rm -f "$S/k2c_build.done" "$S/k2c_boot.done"; echo done > "$S/k2c_relink.done"; }
exit $bz
