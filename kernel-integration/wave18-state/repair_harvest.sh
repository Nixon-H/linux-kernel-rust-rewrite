#!/bin/bash
# Apply completed repair outputs continuously, independent of run completion,
# so a VM reboot cannot strand accepted work. Idempotent via repaired.txt.
set -u
W=/home/ubuntu/w18
exec 6>"$W/repair_harvest.lock"; flock -n 6 || exit 0
for man in $(find "$W/repairs" -name manifest.json 2>/dev/null); do
  d=$(dirname "$man")
  out=$(python3 -I "$W/repair_apply.py" "$d" /home/ubuntu/kernel2 2>&1 | tail -1)
  echo "$(date -Is) $d $out" >> "$W/repair_harvest.log"
done
