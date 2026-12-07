#!/bin/bash
# Self-driving verification queue on the clean tree.
# A batch is only replaced after it relinks cleanly; failures inside a batch are
# demoted by relink_loop (drafts are never deleted), and the loop retries the
# same set until the tree links again.
set -u
W=/home/ubuntu/w18; K2=/home/ubuntu/kernel2; K=/home/ubuntu/kernel2c; S=$W/state
exec 4>"$W/gate.lock"; flock -n 4 || exit 0
[ -f "$S/gate_paused" ] && exit 0
while true; do
  python3 -I "$W/select_gate.py" >> "$W/gate.log" 2>&1
  n=$(grep -c . "$W/gate_next_list.txt" 2>/dev/null || echo 0)
  [ "$n" -eq 0 ] && { echo "$(date -Is) queue empty" >> "$W/gate.log"; touch "$S/gate_done"; break; }
  echo "$(date -Is) batch start n=$n" >> "$W/gate.log"
  python3 -I "$W/replace_refs.py" "$W/gate_next_list.txt" >> "$W/gate.log" 2>&1
  tries=0
  while [ $tries -lt 40 ]; do
    tries=$((tries+1))
    rm -f "$S/k2c_relink.done"
    bash "$W/relink_loop.sh" >> "$W/gate.log" 2>&1
    [ -f "$S/k2c_relink.done" ] && break
    echo "$(date -Is) relink retry $tries (demotions so far: $(grep -c '^DEMOTE' "$W/k2c_fix.log"))" >> "$W/gate.log"
    sleep 10
  done
  if [ ! -f "$S/k2c_relink.done" ]; then
    echo "$(date -Is) batch could not relink; pausing queue for inspection" >> "$W/gate.log"
    cp "$W/gate_next_list.txt" "$W/gate_stuck_batch.txt"
    touch "$S/gate_paused"
    break
  fi
  python3 -I "$W/count_all.py" >> "$W/gate.log" 2>&1
  rm -f "$S/k2c_boot.done" "$W/k2c_boot.log" "$W/k2c-qemu.log"
  bash "$W/k2c_boot.sh" >> "$W/gate.log" 2>&1
  comp=$(grep -o 'COMPLETE=[0-9]*' "$W/k2c_boot.log" 2>/dev/null | cut -d= -f2)
  if [ "${comp:-0}" -ge 1 ]; then
    python3 -I "$W/gate_record.py" "$W/gate_next_list.txt" >> "$W/gate.log" 2>&1
  else
    echo "$(date -Is) boot failed for batch; rejecting batch" >> "$W/gate.log"
    python3 -I "$W/gate_boot_reject.py" "$W/gate_next_list.txt" >> "$W/gate.log" 2>&1
    cat "$W/gate_next_list.txt" >> "$W/gate_boot_failed.txt"
  fi
done
