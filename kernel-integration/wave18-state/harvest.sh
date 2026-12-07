#!/bin/bash
# Continuously parse completed swarm outputs into kernel2 drafts, across all
# wave runs and VM reboots. Output dirs are re-scanned until their run writes
# summary.json; parse_swarm skips drafts that already exist, so repeats are cheap.
set -u
W=/home/ubuntu/w18; K=/home/ubuntu/kernel2
S=$W/state; mkdir -p "$S"
LOG=$W/harvest.log
exec 7>"$W/harvest.lock"; flock -n 7 || exit 0
for man in $(find "$W/waves" -mindepth 4 -maxdepth 6 -name manifest.json 2>/dev/null); do
  d=$(dirname "$man")
  key=$(echo "$d" | md5sum | cut -d' ' -f1)
  if [ -f "$d/summary.json" ] && grep -qx "$key" "$S/harvested.txt" 2>/dev/null; then
    continue
  fi
  out=$(python3 -I "$W/parse_swarm.py" "$d" "$K" 2>&1)
  case "$out" in
    *"written 0 "*"unmapped 0"*) : ;;
    *) echo "$(date -Is) $d $out" >> "$LOG" ;;
  esac
  [ -f "$d/summary.json" ] && echo "$key" >> "$S/harvested.txt"
done
