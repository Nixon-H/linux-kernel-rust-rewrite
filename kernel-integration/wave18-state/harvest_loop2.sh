#!/bin/bash
set -u
while true; do
  bash /home/ubuntu/w18/harvest.sh
  bash /home/ubuntu/w18/repair_harvest.sh
  bash /home/ubuntu/w18/disk_guard.sh
  # apply semantic repair outputs incrementally
  for man in $(find /home/ubuntu/w18/repairs/sem1/out -name manifest.json 2>/dev/null); do
    d=$(dirname "$man")
    python3 -I /home/ubuntu/w18/sem_apply.py "$d" >> /home/ubuntu/w18/sem_apply.log 2>&1
  done
  sleep 20
done
