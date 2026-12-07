#!/bin/bash
cd /home/ubuntu/linux-7.3.7 || exit 1
SER=/home/ubuntu/zcode-parallel/kernel-integration/linux-7.3.7
ok=0; bad=0
while read -r p; do
  [ -z "$p" ] && continue
  case "$p" in \#*) continue;; esac
  if patch -p1 -N --forward --silent < "$SER/$p"; then ok=$((ok+1)); else bad=$((bad+1)); echo "FAIL $p" >> /home/ubuntu/w18/apply_series.log; fi
done < "$SER/series"
echo "ok=$ok bad=$bad" > /home/ubuntu/w18/series-done
