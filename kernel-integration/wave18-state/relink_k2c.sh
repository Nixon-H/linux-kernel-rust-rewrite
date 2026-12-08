#!/bin/bash
# Relink without deleting archives: touch the batch's sources so their objects
# are newer than the archives, which makes kbuild re-archive and re-copy
# vmlinux.a in dependency order. Archive deletion raced with parallel AR.
set -u
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
K=/home/ubuntu/kernel2c; B=/home/ubuntu/k2c-build; W=/home/ubuntu/w18; S=$W/state
if [ -f "$W/gate_next_list.txt" ]; then
  while read -r rel; do
    [ -n "$rel" ] && [ -f "$K/$rel" ] && touch "$K/$rel"
  done < "$W/gate_next_list.txt"
fi
touch "$K/lib/Makefile" 2>/dev/null
cd "$K" || exit 1
make O="$B" LLVM=1 -j6 -k bzImage > "$W/k2c_bz_relink.log" 2>&1; bz=$?
make O="$B" LLVM=1 -j6 -k modules > "$W/k2c_mod_relink.log" 2>&1; md=$?
echo "$(date -Is) relink bz=$bz mod=$md" >> "$W/k2c_relink.log"
[ $bz -eq 0 ] && [ $md -eq 0 ] && { echo done > "$S/k2c_relink.done"; }
exit $bz
