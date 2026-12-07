#!/bin/bash
# Truthful integration loop: every iteration rebuilds archives from scratch
# (so Makefile object-list edits are always honoured), then fix/demote failures.
set -u
W=/home/ubuntu/w18; S=$W/state; B=/home/ubuntu/k2c-build
exec 5>"$W/relink.lock"; flock 5
: > "$W/k2c_relink.log"
i=0
while [ $i -lt 10 ]; do
  i=$((i+1))
  find "$B" -name '*.a' -delete
  bash "$W/relink_k2c.sh"
  rc=$?
  if [ $rc -eq 0 ]; then
    echo done > "$S/k2c_relink.done"
    rm -f "$S/k2c_build.done" "$S/k2c_boot.done"
    exit 0
  fi
  r=$(python3 -I "$W/k2c_fix.py" "$W/k2c_bz_relink.log" "$W/k2c_mod_relink.log" 2>&1 | tail -1)
  echo "$(date -Is) iter=$i fix: $r" >> "$W/k2c_relink.log"
  case "$r" in *"ambiguity_repairs 0 demoted 0"*) echo "stuck at iter $i" >> "$W/k2c_relink.log"; exit 1;; esac
done
echo "iteration cap reached" >> "$W/k2c_relink.log"
exit 1
