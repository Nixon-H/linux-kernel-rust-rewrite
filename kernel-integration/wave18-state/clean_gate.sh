#!/bin/bash
# Clean-build verification gate: each batch is integrated into the source tree,
# then a disposable build directory is built from scratch. Only a clean build
# followed by a successful boot credits the batch; failures are demoted and reverted.
set -u
W=/home/ubuntu/w18; K=/home/ubuntu/kernel2c; B=/home/ubuntu/k2v-build; S=$W/state
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
exec 9>"$W/clean_gate.lock"; flock -n 9 || exit 0
[ -f "$S/gate_paused" ] && exit 0
mkdir -p "$B"
while true; do
  python3 -I "$W/select_gate.py" >> "$W/clean_gate.log" 2>&1
  n=$(grep -c . "$W/gate_next_list.txt" 2>/dev/null || echo 0)
  [ "$n" -eq 0 ] && { echo "$(date -Is) queue empty" >> "$W/clean_gate.log"; touch "$S/gate_done"; break; }
  echo "$(date -Is) batch start n=$n" >> "$W/clean_gate.log"
  python3 -I "$W/replace_refs.py" "$W/gate_next_list.txt" >> "$W/clean_gate.log" 2>&1
  rm -rf "$B"; mkdir -p "$B/scripts"; cp /home/ubuntu/k2c-build/.config "$B/.config"; cp /home/ubuntu/k2c-build/scripts/target.json "$B/scripts/target.json" 2>/dev/null || true
  cd "$K" || exit 1
  make O="$B" LLVM=1 olddefconfig >/dev/null 2>&1
  make O="$B" LLVM=1 -j6 prepare > "$W/cg_prepare.log" 2>&1
  make O="$B" LLVM=1 -j6 -k bzImage > "$W/cg_bz.log" 2>&1; bz=$?
  make O="$B" LLVM=1 -j6 -k modules > "$W/cg_mod.log" 2>&1; md=$?
  echo "$(date -Is) clean build bz=$bz mod=$md" >> "$W/clean_gate.log"
  [ $bz -ne 0 ] || [ $md -ne 0 ] && KBUILD_DIR=$B python3 -I "$W/k2c_fix.py" "$W/cg_bz.log" "$W/cg_mod.log" >> "$W/clean_gate.log" 2>&1
  if [ $bz -ne 0 ] || [ $md -ne 0 ]; then
    rm -rf "$B"; mkdir -p "$B/scripts"; cp /home/ubuntu/k2c-build/.config "$B/.config"; cp /home/ubuntu/k2c-build/scripts/target.json "$B/scripts/target.json" 2>/dev/null || true
    make O="$B" LLVM=1 olddefconfig >/dev/null 2>&1
    make O="$B" LLVM=1 -j6 prepare > "$W/cg_prepare.log" 2>&1
    make O="$B" LLVM=1 -j6 -k bzImage > "$W/cg_bz.log" 2>&1; bz=$?
    make O="$B" LLVM=1 -j6 -k modules > "$W/cg_mod.log" 2>&1; md=$?
    echo "$(date -Is) retry build bz=$bz mod=$md" >> "$W/clean_gate.log"
  fi
  if [ $bz -ne 0 ] || [ $md -ne 0 ]; then
    echo "$(date -Is) batch rejected" >> "$W/clean_gate.log"
    python3 -I "$W/gate_boot_reject.py" "$W/gate_next_list.txt" >> "$W/clean_gate.log" 2>&1
    cat "$W/gate_next_list.txt" >> "$W/gate_boot_failed.txt"
    continue
  fi
  KBUILD_DIR=$B python3 -I "$W/count_all.py" >> "$W/clean_gate.log" 2>&1
  IMG="$B/arch/x86/boot/bzImage" LOGBASE="$W/k2v" bash "$W/k2v_boot.sh" >> "$W/clean_gate.log" 2>&1
  comp=$(grep -o 'COMPLETE=[0-9]*' "$W/k2v_boot.log" 2>/dev/null | cut -d= -f2)
  if [ "${comp:-0}" -ge 1 ]; then
    KBUILD_DIR=$B python3 -I "$W/gate_record.py" "$W/gate_next_list.txt" >> "$W/clean_gate.log" 2>&1
  else
    echo "$(date -Is) boot failed; rejecting batch" >> "$W/clean_gate.log"
    python3 -I "$W/gate_boot_reject.py" "$W/gate_next_list.txt" >> "$W/clean_gate.log" 2>&1
    cat "$W/gate_next_list.txt" >> "$W/gate_boot_failed.txt"
  fi
done
