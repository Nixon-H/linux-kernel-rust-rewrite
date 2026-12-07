#!/bin/bash
# Continuous 1:1 parity repair pool. Runs on the VM only.
set -u
W=/home/ubuntu/w18; K=/home/ubuntu/kernel2
MODEL=${1:-subq-savant-1.4-free}; TAG=${2:-rep1}; ENVF=${3:-$W/env}; CURLF=${4:-$W/curl_chat.sh}
SHARD=${5:-0}; MOD=${6:-1}; LIMIT=${7:-600}; CONC=${8:-12}
D=$W/repairs/$TAG; mkdir -p "$D"
export SWARM_BASE=$W SWARM_ENV=$ENVF SWARM_CURL=$CURLF SWARM_TEMPERATURE=1 SWARM_NAMESPACE=$TAG
while true; do
  # refresh parity view when stale
  if [ ! -f "$W/parity_bad.json" ] || [ $(( $(date +%s) - $(stat -c %Y "$W/parity_bad.json") )) -gt 21600 ]; then
    find "$K" -name '*_rust.rs' | sed "s|^$K/||" | sort > "$D/all_drafts.txt"
    python3 -I "$W/parity.py" "$K" "$D/all_drafts.txt" "$W/parity_all.json" > "$D/parity.log" 2>&1
    python3 -I - <<'PY'
import json
d=json.load(open('/home/ubuntu/w18/parity_all.json'))
out=[{'p':x['path'],'me':x['missing_exports'],'ee':x['extra_exports'],'mf':x['missing_funcs']} for x in d if not (x['exports_ok'] and x['funcs_ok'])]
json.dump(out,open('/home/ubuntu/w18/parity_bad.json','w'))
PY
  fi
  python3 -I "$W/repair_manifest.py" "$W/parity_bad.json" "$K" "$MODEL" "$D/manifest.json" "$LIMIT" "$SHARD" "$MOD" >> "$D/run.log" 2>&1 || { sleep 60; continue; }
  n=$(python3 -I -c "import json;print(len(json.load(open('$D/manifest.json'))))" 2>/dev/null || echo 0)
  [ "$n" -eq 0 ] && { echo "$(date -Is) no remaining <=2 repairs" >> "$D/run.log"; break; }
  rm -rf "$D/out"
  SWARM_OUTROOT="$D/out" python3 -I "$W/swarm.py" "$D/manifest.json" "$CONC" >> "$D/swarm.log" 2>&1
  OUT=$(ls -d "$D/out"/*/ 2>/dev/null | head -1)
  [ -n "$OUT" ] && python3 -I "$W/repair_apply.py" "$OUT" "$K" >> "$D/run.log" 2>&1
  sleep 15
done
