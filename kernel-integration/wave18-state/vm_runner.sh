#!/bin/bash
# Runs entirely on the Devin VM. No file transfers.
# Usage: vm_runner.sh <model> <tag> <concurrency> <start_wave> <N> <IDX> <MOD>
set -u
MODEL=${1:?}; TAG=${2:?}; CONC=${3:-12}; START=${4:-1}; N=${5:-1000}; IDX=${6:-0}; MOD=${7:-1}
STAGE=/home/ubuntu/w18
K=/home/ubuntu/kernel2
mkdir -p "$STAGE/waves/$TAG"
LEDGER="$STAGE/waves/LEDGER.md"; touch "$LEDGER"
log(){ echo "$(date -Is) $*" >> "$STAGE/waves/$TAG/runner.log"; }

for wave in $(seq "$START" 200); do
  W=$(printf "%s-w%03d" "$TAG" "$wave")
  D="$STAGE/waves/$TAG/$W"; mkdir -p "$D"
  log "wave $W start"
  bash "$STAGE/select_wave_all.sh" "$W" "$N" "$IDX" "$MOD" "${WAVE_OFFSET:-0}" >> "$D/runner.log" 2>&1
  n=$(wc -l < "/tmp/wave_$W.txt")
  echo "| $W | $n | $(date -Is) | $MODEL | selected |" >> "$LEDGER"
  [ "$n" -eq 0 ] && { log "no files left"; break; }

  python3 -I "$STAGE/gen_vm_manifest.py" "/tmp/wave_$W.txt" "$D/manifest.json" "$MODEL" "$K" >> "$D/runner.log" 2>&1
  SWARM_OUTROOT="$D/out" python3 -I "$STAGE/swarm.py" "$D/manifest.json" "$CONC" > "$D/swarm.log" 2>&1
  log "swarm: $(tail -1 "$D/swarm.log")"

  OUT=$(ls -d "$D/out"/*/ 2>/dev/null | head -1)
  if [ -n "$OUT" ]; then
    python3 -I "$STAGE/parse_swarm.py" "$OUT" "$K" >> "$D/runner.log" 2>&1
  fi
  made=$(grep -c '^OK\|written' "$D/runner.log" 2>/dev/null || true)
  echo "| $W | $n | $(date -Is) | $MODEL | done |" >> "$LEDGER"
  # record misses for retry
  while read -r f; do [ -f "$K/${f%.c}_rust.rs" ] || echo "$f"; done < "/tmp/wave_$W.txt" >> "$STAGE/waves/$TAG/missed.txt"
done
log "runner finished"
