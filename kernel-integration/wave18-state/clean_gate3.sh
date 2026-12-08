#!/bin/bash
# Clean-build verification gate with reboot resumption. Each batch is integrated
# into the source tree, built in a disposable directory that starts empty, and
# only credited after a clean link and a successful boot. If the VM reboots
# mid-build, the same batch resumes in the same (still-empty-at-start) tree
# instead of being discarded.
set -u
W=/home/ubuntu/w18; K=/home/ubuntu/kernel2c; B=/home/ubuntu/k2v-build; S=$W/state
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
exec 9>"$W/clean_gate.lock"; flock -n 9 || exit 0
[ -f "$S/gate_paused" ] && exit 0
mkdir -p "$B"
while true; do
  if [ -f "$S/cg_inflight" ] && [ -s "$W/gate_next_list.txt" ] && [ -f "$B/.config" ]; then
    n=$(grep -c . "$W/gate_next_list.txt")
    echo "$(date -Is) resuming batch n=$n" >> "$W/clean_gate.log"
  else
    python3 -I "$W/select_gate.py" >> "$W/clean_gate.log" 2>&1
    n=$(grep -c . "$W/gate_next_list.txt" 2>/dev/null || echo 0)
    [ "$n" -eq 0 ] && { echo "$(date -Is) queue empty" >> "$W/clean_gate.log"; touch "$S/gate_done"; break; }
    echo "$(date -Is) batch start n=$n" >> "$W/clean_gate.log"
    python3 -I "$W/replace_refs.py" "$W/gate_next_list.txt" >> "$W/clean_gate.log" 2>&1
    rm -rf "$B"; mkdir -p "$B/scripts"
    cp /home/ubuntu/k2c-build/.config "$B/.config" || { echo "$(date -Is) no config" >> "$W/clean_gate.log"; sleep 30; continue; }
    cp /home/ubuntu/k2c-build/scripts/target.json "$B/scripts/target.json" 2>/dev/null || true
    touch "$S/cg_inflight"
  fi
  cd "$K" || exit 1
  make O="$B" LLVM=1 olddefconfig >/dev/null 2>&1
  make O="$B" LLVM=1 -j6 prepare > "$W/cg_prepare.log" 2>&1
  make O="$B" LLVM=1 -j6 -k bzImage > "$W/cg_bz.log" 2>&1; bz=$?
  make O="$B" LLVM=1 -j6 -k modules > "$W/cg_mod.log" 2>&1; md=$?
  echo "$(date -Is) clean build bz=$bz mod=$md" >> "$W/clean_gate.log"
  [ $bz -ne 0 ] || [ $md -ne 0 ] && KBUILD_DIR=$B python3 -I "$W/k2c_fix.py" "$W/cg_bz.log" "$W/cg_mod.log" >> "$W/clean_gate.log" 2>&1
  attempt=1
  while { [ $bz -ne 0 ] || [ $md -ne 0 ]; } && [ $attempt -lt 4 ]; do
    attempt=$((attempt+1))
    make O="$B" LLVM=1 -j6 -k bzImage > "$W/cg_bz.log" 2>&1; bz=$?
    make O="$B" LLVM=1 -j6 -k modules > "$W/cg_mod.log" 2>&1; md=$?
    echo "$(date -Is) retry $attempt build bz=$bz mod=$md" >> "$W/clean_gate.log"
    [ $bz -ne 0 ] || [ $md -ne 0 ] && KBUILD_DIR=$B python3 -I "$W/k2c_fix.py" "$W/cg_bz.log" "$W/cg_mod.log" >> "$W/clean_gate.log" 2>&1
  done
  if [ $bz -ne 0 ] || [ $md -ne 0 ]; then
    echo "$(date -Is) batch rejected" >> "$W/clean_gate.log"
    python3 -I "$W/gate_boot_reject.py" "$W/gate_next_list.txt" >> "$W/clean_gate.log" 2>&1
    cat "$W/gate_next_list.txt" >> "$W/gate_boot_failed.txt"
    rm -f "$S/cg_inflight"
    continue
  fi
  KBUILD_DIR=$B python3 -I "$W/count_all.py" >> "$W/clean_gate.log" 2>&1
  rm -f "$W/k2v-boot.log" "$W/k2v-qemu.log"
  IMG="$B/arch/x86/boot/bzImage" LOGBASE="$W/k2v" bash "$W/k2v_boot.sh" >> "$W/clean_gate.log" 2>&1
  comp=$(grep -o 'COMPLETE=[0-9]*' "$W/k2v-boot.log" 2>/dev/null | cut -d= -f2)
  if [ "${comp:-0}" -ge 1 ]; then
    KBUILD_DIR=$B python3 -I "$W/gate_record.py" "$W/gate_next_list.txt" >> "$W/clean_gate.log" 2>&1
  else
    echo "$(date -Is) boot failed; rejecting batch" >> "$W/clean_gate.log"
    python3 -I "$W/gate_boot_reject.py" "$W/gate_next_list.txt" >> "$W/clean_gate.log" 2>&1
    cat "$W/gate_next_list.txt" >> "$W/gate_boot_failed.txt"
  fi
  rm -f "$S/cg_inflight"
done
