#!/bin/bash
set -u
W=/home/ubuntu/w18; K=/home/ubuntu/kernel2c; B=/home/ubuntu/k2c-build; S=$W/state
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
mkdir -p "$S"
exec 9>"$W/k2c.lock"; flock -n 9 || exit 0
if [ ! -f "$S/k2c_apply.done" ]; then
  rm -rf "$K"; mkdir -p "$K"
  tar xf /home/ubuntu/linux-7.3.7.tar.xz -C "$K" --strip-components=1 || exit 1
  cd "$K" || exit 1
  SER=/home/ubuntu/zcode-parallel/kernel-integration/linux-7.3.7
  : > "$W/k2c_apply.log"
  ok=0; bad=0
  while read -r p; do
    [ -z "$p" ] && continue
    case "$p" in \#*) continue;; esac
    if patch -p1 -N --forward --silent < "$SER/$p" 2>>"$W/k2c_apply.log"; then ok=$((ok+1)); else bad=$((bad+1)); echo "FAIL $p" >> "$W/k2c_apply.log"; fi
  done < "$SER/series"
  echo "APPLY ok=$ok bad=$bad" >> "$W/k2c_apply.log"
  python3 -I "$W/fixup_k2c.py" >> "$W/k2c_apply.log" 2>&1
  echo done > "$S/k2c_apply.done"
fi
mkdir -p "$B"; [ -f "$B/.config" ] || cp /home/ubuntu/k2-build/.config "$B/.config"
cd "$K" || exit 1
: > "$W/k2c_build.log"
attempt=0
while [ $attempt -lt 12 ]; do
  attempt=$((attempt+1))
  make O="$B" LLVM=1 -j8 -k bzImage > "$W/k2c_bz.log" 2>&1; bz=$?
  make O="$B" LLVM=1 -j8 -k modules > "$W/k2c_mod.log" 2>&1; md=$?
  echo "$(date -Is) try=$attempt bz=$bz mod=$md" >> "$W/k2c_build.log"
  if [ $bz -eq 0 ] && [ $md -eq 0 ]; then echo done > "$S/k2c_build.done"; exit 0; fi
  r=$(python3 -I "$W/k2c_fix.py" "$W/k2c_bz.log" "$W/k2c_mod.log" 2>&1 | tail -1)
  echo "$(date -Is) fix: $r" >> "$W/k2c_build.log"
  case "$r" in
    *"ambiguity_repairs 0 demoted 0"*) echo FAIL > "$S/k2c_build.fail"; exit 1;;
  esac
done
echo FAIL > "$S/k2c_build.fail"; exit 1
