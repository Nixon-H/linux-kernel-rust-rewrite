#!/bin/bash
# Relink with serial per-directory archive rebuilds. Makefile edits change an
# archive's member list without changing object mtimes, so kbuild can skip the
# re-archive; rebuilding each affected directory's archive with -j1 forces the
# membership, and only then do we run the parallel link.
set -u
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
K=/home/ubuntu/kernel2c; B=/home/ubuntu/k2c-build; W=/home/ubuntu/w18; S=$W/state
mkdir -p /tmp/relinkdirs
: > /tmp/relinkdirs/list
if [ -f "$W/k2c_fix.log" ]; then
  grep '^DEMOTE ' "$W/k2c_fix.log" | awk '{print $2}' | xargs -r -n1 dirname >> /tmp/relinkdirs/list
fi
echo lib >> /tmp/relinkdirs/list
echo lib/zstd >> /tmp/relinkdirs/list
if [ -f "$W/gate_next_list.txt" ]; then
  while read -r rel; do
    [ -n "$rel" ] && echo "$(dirname "$rel")" >> /tmp/relinkdirs/list
  done < "$W/gate_next_list.txt"
fi
sort -u /tmp/relinkdirs/list -o /tmp/relinkdirs/list
cd "$K" || exit 1
while read -r d; do
  [ -z "$d" ] && continue
  rm -f "$B/$d/built-in.a" "$B/$d/lib.a" 2>/dev/null
  make O="$B" LLVM=1 -j1 "$d/built-in.a" >> "$W/k2c_ar.log" 2>&1 || true
done < /tmp/relinkdirs/list
rm -f "$B/vmlinux.a" "$B/vmlinux.o"
make O="$B" LLVM=1 -j6 -k bzImage > "$W/k2c_bz_relink.log" 2>&1; bz=$?
make O="$B" LLVM=1 -j6 -k modules > "$W/k2c_mod_relink.log" 2>&1; md=$?
echo "$(date -Is) relink bz=$bz mod=$md" >> "$W/k2c_relink.log"
[ $bz -eq 0 ] && [ $md -eq 0 ] && { echo done > "$S/k2c_relink.done"; }
exit $bz
