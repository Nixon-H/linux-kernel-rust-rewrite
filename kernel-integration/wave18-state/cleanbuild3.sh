#!/bin/bash
# Resumable canonical build: never wipes the build directory, so a VM reboot
# only costs the interrupted objects. Immutable: do not edit while running.
set -u
W=/home/ubuntu/w18; K=/home/ubuntu/kernel2c; B=/home/ubuntu/k2c-build
exec 3>"$W/cleanbuild3.lock"; flock -n 3 || exit 0
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
mkdir -p "$B"
[ -f "$B/.config" ] || cp /home/ubuntu/k2-build/.config "$B/.config"
cd "$K" || exit 1
attempt=0
while [ $attempt -lt 3 ]; do
  attempt=$((attempt+1))
  make O="$B" LLVM=1 -j6 -k bzImage > "$W/cb3_bz.log" 2>&1; bz=$?
  make O="$B" LLVM=1 -j6 -k modules > "$W/cb3_mod.log" 2>&1; md=$?
  cp -f "$W/cb3_bz.log" "$W/cb3_bz.last.log" 2>/dev/null
  echo "$(date -Is) cleanbuild3 attempt=$attempt bz=$bz mod=$md" >> "$W/k2c_relink.log"
  if [ $bz -eq 0 ] && [ $md -eq 0 ]; then echo done > "$W/state/k2c_relink.done"; exit 0; fi
  # demote/triage whatever failed, then let the next attempt continue
  python3 -I "$W/k2c_fix.py" "$W/cb3_bz.log" "$W/cb3_mod.log" > "$W/cb3_fix.out" 2>&1 || true
done
exit 1
