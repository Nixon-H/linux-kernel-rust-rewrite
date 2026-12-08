#!/bin/bash
set -u
W=/home/ubuntu/w18; K=/home/ubuntu/kernel2; D=$W/repairs/sem1; mkdir -p "$D"
export SWARM_BASE=$W SWARM_ENV=$W/env SWARM_CURL=$W/curl_chat.sh SWARM_TEMPERATURE=1 SWARM_NAMESPACE=sem1
while true; do
  python3 -I "$W/sem_manifest.py" subq-savant-1.4-free "$D/manifest.json" 400 0 1 >> "$D/run.log" 2>&1
  n=$(python3 -I -c "import json;print(len(json.load(open('$D/manifest.json'))))" 2>/dev/null || echo 0)
  [ "$n" -eq 0 ] && { echo "$(date -Is) semantic queue empty" >> "$D/run.log"; break; }
  rm -rf "$D/out"
  SWARM_OUTROOT="$D/out" python3 -I "$W/swarm.py" "$D/manifest.json" 10 >> "$D/swarm.log" 2>&1
  OUT=$(ls -d "$D/out"/*/ 2>/dev/null | head -1)
  [ -n "$OUT" ] && python3 -I "$W/sem_apply.py" "$OUT" >> "$D/run.log" 2>&1
  sleep 15
done
