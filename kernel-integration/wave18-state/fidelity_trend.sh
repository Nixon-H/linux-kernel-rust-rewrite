#!/bin/bash
W=/home/ubuntu/w18
while true; do
  python3 -I /home/ubuntu/w18/fidelity.py > /tmp/fid.out 2>/dev/null || true
  line=$(grep '^pairs ' /tmp/fid.out | tail -1)
  [ -n "$line" ] && echo "$(date -Is) $line" >> "$W/fidelity_trend.tsv"
  cp "$W/fidelity.json" "$W/fidelity_latest.json" 2>/dev/null
  sleep 1800
done
