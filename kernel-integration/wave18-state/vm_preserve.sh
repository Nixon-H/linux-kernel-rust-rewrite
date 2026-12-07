#!/bin/bash
# Persist everything that matters to GitHub on a timer:
#  - a drafts snapshot tarball (never overwritten, one per run)
#  - the verified set, repair ledger, gate ledgers, fix log, status doc
#  - every control script that drives the VM
set -u
W=/home/ubuntu/w18
K=/home/ubuntu/kernel2
R=/home/ubuntu/zcode-parallel
B=/home/ubuntu/repos/linux-kernel-rust-rewrite
mkdir -p "$W/snapshots"
while true; do
  TS=$(date +%Y%m%d-%H%M%S)
  tar czf "$W/snapshots/drafts-$TS.tgz" -C "$K" $(find "$K" -name '*_rust.rs' -printf '%P\n') 2>/dev/null
  cd "$R" || exit 1
  git checkout -q zcode/drafts-wave18 2>/dev/null || git checkout -q -b zcode/drafts-wave18
  git pull -q --rebase origin zcode/drafts-wave18 2>/dev/null || true
  cp "$W/snapshots/drafts-$TS.tgz" drafts-snapshot.tgz
  mkdir -p kernel-integration/wave18-state
  S=kernel-integration/wave18-state
  cp "$W/verified_linked.txt" "$W/vlist.txt" "$W/repaired.txt" "$W/k2c_fix.log" 2>/dev/null "$S/"
  cp "$W/gate_ok.txt" "$W/gate_bad.txt" "$W/gate_done.txt" "$W/gate_boot_failed.txt" 2>/dev/null "$S/"
  cp "$W/parity_all.json" "$W/parity_bad.json" 2>/dev/null "$S/"
  cp "$W/WAVE18_STATUS.md" "$S/" 2>/dev/null
  cp "$W"/*.sh "$W"/*.py "$S/" 2>/dev/null
  # never persist credentials
  rm -f "$S"/env* "$S"/curl_chat* 2>/dev/null
  git add drafts-snapshot.tgz "$S"
  git -c user.name=zcode -c user.email=zcode@local commit -q -m "Persist state $TS (drafts + verified + ledgers + scripts)" || true
  git push origin HEAD:refs/heads/zcode/drafts-wave18 2>/dev/null || { git pull -q --rebase origin zcode/drafts-wave18 2>/dev/null || true; git push origin HEAD:refs/heads/zcode/drafts-wave18 2>/dev/null || true; }
  cd "$B" || exit 1
  git push origin zcode/drafts-wave18 2>/dev/null || true
  ls -1t "$W/snapshots"/drafts-*.tgz 2>/dev/null | tail -n +4 | xargs -r rm -f
  sleep 600
done
