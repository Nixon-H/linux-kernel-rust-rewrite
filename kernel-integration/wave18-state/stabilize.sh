#!/bin/bash
# Stabilization pass: with batch selection frozen, iterate build -> k2c_fix
# demotion until the current tree links, then boot it and credit the linked set.
set -u
W=/home/ubuntu/w18; K=/home/ubuntu/kernel2c; B=/home/ubuntu/k2v-build; S=$W/state
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
cd "$K" || exit 1
if [ ! -f "$B/.config" ]; then
  echo "$(date -Is) no build tree config; aborting" >> "$W/stabilize.log"
  rm -f "$S/stab_wanted"
  exit 1
fi
make O="$B" LLVM=1 olddefconfig >/dev/null 2>&1
make O="$B" LLVM=1 -j6 prepare > "$W/stab_prepare.log" 2>&1
round=0
bz=1; md=1
while [ $round -lt 40 ]; do
  round=$((round+1))
  make O="$B" LLVM=1 -j6 -k bzImage > "$W/stab_bz.log" 2>&1; bz=$?
  make O="$B" LLVM=1 -j6 -k modules > "$W/stab_mod.log" 2>&1; md=$?
  echo "$(date -Is) round $round bz=$bz mod=$md" >> "$W/stabilize.log"
  [ $bz -eq 0 ] && [ $md -eq 0 ] && break
  KBUILD_DIR=$B python3 -I "$W/k2c_fix.py" "$W/stab_bz.log" "$W/stab_mod.log" >> "$W/stabilize.log" 2>&1
done
if [ $bz -ne 0 ] || [ $md -ne 0 ]; then
  echo "$(date -Is) STAB_LINK_FAIL after $round rounds" >> "$W/stabilize.log"
  exit 2
fi
KBUILD_DIR=$B python3 -I "$W/count_all.py" >> "$W/stabilize.log" 2>&1
rm -f "$W/k2v-boot.log" "$W/k2v-qemu.log"
IMG="$B/arch/x86/boot/bzImage" LOGBASE="$W/k2v" bash "$W/k2v_boot.sh" >> "$W/stabilize.log" 2>&1
comp=$(grep -o 'COMPLETE=[0-9]*' "$W/k2v-boot.log" 2>/dev/null | cut -d= -f2)
if [ "${comp:-0}" -ge 1 ]; then
  python3 -I - <<'PY' >> "$W/stabilize.log" 2>&1
from pathlib import Path
W = Path('/home/ubuntu/w18')
linked = [l for l in (W/'verified_linked.txt').read_text().split() if l]
prev = set((W/'gate_ok.txt').read_text().split()) if (W/'gate_ok.txt').is_file() else set()
new = [l for l in linked if l not in prev]
with open(W/'gate_ok.txt','a') as f: f.write('\n'.join(new) + ('\n' if new else ''))
with open(W/'gate_done.txt','a') as f: f.write('\n'.join(new) + ('\n' if new else ''))
print('STAB_CREDITED', len(new))
PY
  echo "$(date -Is) STAB_OK" >> "$W/stabilize.log"
else
  echo "$(date -Is) STAB_BOOT_FAIL" >> "$W/stabilize.log"
fi
rm -f "$S/stab_wanted"
