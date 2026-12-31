#!/bin/bash
# Host-only differential harness driver.  The object copies are validation-only
# and never participate in the kernel build.
set -euo pipefail
ED="$(cd "$(dirname "$0")" && pwd)"
WORK="$ED/host-differential"
mkdir -p "$WORK" "$ED/oracle-objects"
ORACLE_SRC=/home/nixon/kernel-build-env/build/lib/rhashtable.o
RUST_SRC="$ED/oracle-objects/rhashtable-rust-standalone.o"

if [ ! -f "$RUST_SRC" ]; then
  echo "missing rust standalone object copy: $RUST_SRC" >&2
  exit 2
fi

cp "$ORACLE_SRC" "$WORK/rhashtable-oracle-harness.o"
cp "$RUST_SRC" "$WORK/rhashtable-rust-harness.o"

for obj in "$WORK/rhashtable-oracle-harness.o" "$WORK/rhashtable-rust-harness.o"; do
  objcopy \
    --remove-section=.export_symbol \
    --remove-section=.rela.export_symbol \
    --remove-section=.discard.addressable \
    --remove-section=.rela.discard.addressable \
    "$obj" 2>/dev/null || true
  objcopy \
    --globalize-symbol=jhash \
    --globalize-symbol=jhash2 \
    --globalize-symbol=rhashtable_jhash2 \
    --globalize-symbol=fls_long \
    --globalize-symbol=rht_deferred_worker \
    --globalize-symbol=rht_deferred_irq_work \
    --globalize-symbol=bucket_table_free \
    "$obj"
  # Replace only decoded cli/sti instruction bytes with same-length nops.
  # These are privileged in ring 3.  No other instruction byte is rewritten.
  OBJ="$obj" python3 - <<'PY'
import os, re, struct, subprocess
obj = os.environ['OBJ']
text = subprocess.check_output(['objdump', '-dr', '--no-show-raw-insn', obj], text=True)
offsets = []
for line in text.splitlines():
    m = re.match(r'^\s*([0-9a-f]+):\s*(cli|sti)\s*$', line)
    if m:
        offsets.append((int(m.group(1), 16), m.group(2)))
# Patch the ELF section bytes in place.  objcopy --update-section would drop
# .rela.text entirely, destroying every implementation relocation; direct
# in-place patching preserves the relocation object byte-for-byte otherwise.
blob = bytearray(open(obj, 'rb').read())
if blob[:4] != b'\x7fELF' or blob[4] != 2 or blob[5] != 1:
    raise SystemExit(f'{obj}: not an ELF64 little-endian object')
e_shoff = struct.unpack_from('<Q', blob, 0x28)[0]
e_shentsize = struct.unpack_from('<H', blob, 0x3a)[0]
e_shnum = struct.unpack_from('<H', blob, 0x3c)[0]
e_shstrndx = struct.unpack_from('<H', blob, 0x3e)[0]
sh = []
for i in range(e_shnum):
    base = e_shoff + i * e_shentsize
    vals = struct.unpack_from('<IIQQQQIIQQ', blob, base)
    sh.append(vals)
strsec = sh[e_shstrndx]
strtab = bytes(blob[strsec[4]:strsec[4] + strsec[5]])
def secname(vals):
    end = strtab.index(b'\0', vals[0])
    return strtab[vals[0]:end].decode()
textsec = None
for vals in sh:
    if secname(vals) == '.text':
        textsec = vals
        break
if textsec is None:
    raise SystemExit(f'{obj}: no .text section')
file_off, text_size = textsec[4], textsec[5]
for off, insn in offsets:
    want = 0xfa if insn == 'cli' else 0xfb
    pos = file_off + off
    if off >= text_size or blob[pos] != want:
        raise SystemExit(f'{obj}: byte mismatch for {insn} at {off:x}: {blob[pos]:02x}')
    blob[pos] = 0x90
open(obj, 'wb').write(blob)
print(f'{os.path.basename(obj)} privileged-nops={len(offsets)} offsets=' + ','.join(hex(x[0]) for x in offsets))
PY
done

gcc -O2 -g -fno-omit-frame-pointer -fno-stack-protector -Wall -Wextra \
  -c "$ED/rhashtable_differential.c" -o "$WORK/rhashtable_differential.o"

link_one() {
  local obj="$1" out="$2"
  gcc -no-pie -O2 -pthread \
    "$obj" "$WORK/rhashtable_differential.o" \
    -Wl,--defsym=__preempt_count=harness_percpu_area+0x50 \
    -o "$out"
}
link_one "$WORK/rhashtable-oracle-harness.o" "$WORK/rhashtable-oracle"
link_one "$WORK/rhashtable-rust-harness.o" "$WORK/rhashtable-rust"

set +e
"$WORK/rhashtable-oracle" > "$WORK/oracle.out" 2> "$WORK/oracle.err"
oracle_rc=$?
"$WORK/rhashtable-rust" > "$WORK/rust.out" 2> "$WORK/rust.err"
rust_rc=$?
set -e
echo "oracle_rc=$oracle_rc rust_rc=$rust_rc"
if [ "$oracle_rc" -ne 0 ] || [ "$rust_rc" -ne 0 ]; then
  echo "harness execution failure" >&2
  echo "oracle stderr:" >&2; cat "$WORK/oracle.err" >&2
  echo "rust stderr:" >&2; cat "$WORK/rust.err" >&2
  exit 2
fi
if diff -u "$WORK/oracle.out" "$WORK/rust.out" > "$WORK/differential.diff"; then
  echo "DIFFERENTIAL_MATCH=1"
  tail -1 "$WORK/oracle.out"
else
  echo "DIFFERENTIAL_MATCH=0"
  head -120 "$WORK/differential.diff"
  exit 3
fi
