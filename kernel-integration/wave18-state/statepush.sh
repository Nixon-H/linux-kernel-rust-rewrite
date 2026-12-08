#!/bin/bash
W=/home/ubuntu/w18; R=/home/ubuntu/zcode-parallel
while true; do
  cp "$W/cap_results.tsv" "$W/fidelity_trend.tsv" "$W/fidelity.json" "$W/repaired.txt" "$W/verified_linked.txt" "$W/gate_ok.txt" "$W/gate_bad.txt" "$R/kernel-integration/wave18-state/" 2>/dev/null
  cd "$R" || exit 1
  git add kernel-integration/wave18-state/ 2>/dev/null
  if ! git diff --cached --quiet; then
    git -c user.name=zcode -c user.email=zcode@local commit -q -m "state: verification artifacts $(date -u +%FT%TZ)"
    git push origin HEAD:refs/heads/zcode/drafts-wave18 2>/dev/null || true
  fi
  sleep 600
done
