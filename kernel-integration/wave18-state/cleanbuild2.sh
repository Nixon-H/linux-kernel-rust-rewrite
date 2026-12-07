#!/bin/bash
# Clean canonical build. Never edit this file while it runs: bash reads the
# script incrementally and in-place edits corrupt execution.
set -u
W=/home/ubuntu/w18; K=/home/ubuntu/kernel2c; B=/home/ubuntu/k2c-build
exec 3>"$W/cleanbuild2.lock"; flock -n 3 || exit 0
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
pkill -f '^bash /home/ubuntu/w18/relink_k2c.sh' 2>/dev/null
pkill -f "make O=$B" 2>/dev/null
sleep 2
rm -rf "$B"; mkdir -p "$B"
cp /home/ubuntu/k2-build/.config "$B/.config"
cd "$K" || exit 1
make O="$B" LLVM=1 olddefconfig > "$W/clean_cfg.log" 2>&1
make O="$B" LLVM=1 -j6 -k bzImage > "$W/clean_bz.log" 2>&1; bz=$?
make O="$B" LLVM=1 -j6 -k modules > "$W/clean_mod.log" 2>&1; md=$?
cp -f "$W/clean_bz.log" "$W/clean_bz.last.log" 2>/dev/null
cp -f "$W/clean_mod.log" "$W/clean_mod.last.log" 2>/dev/null
echo "$(date -Is) cleanbuild2 bz=$bz mod=$md" >> "$W/k2c_relink.log"
rm -f "$W/state/k2c_build.fail"
[ $bz -eq 0 ] && [ $md -eq 0 ] && { echo done > "$W/state/k2c_relink.done"; }
exit $bz
