#!/bin/bash
# Host-only iov_iter differential harness driver.  The object copies are
# validation-only and never participate in the kernel build.
set -euo pipefail
ED="$(cd "$(dirname "$0")" && pwd)"
WORK="$ED/host-differential"
mkdir -p "$WORK" "$ED/oracle-objects"
ORACLE_SRC=/home/nixon/kernel-build-env/build/lib/iov_iter.o
RUST_SRC="$ED/oracle-objects/iov_iter-rust-standalone.o"

if [ ! -f "$ORACLE_SRC" ]; then
  echo "missing oracle object: $ORACLE_SRC" >&2
  exit 2
fi
if [ ! -f "$RUST_SRC" ]; then
  echo "missing rust standalone object copy: $RUST_SRC" >&2
  exit 2
fi

cp "$ORACLE_SRC" "$WORK/iov_iter-oracle-harness.o"
cp "$RUST_SRC" "$WORK/iov_iter-rust-harness.o"
sha256sum "$ORACLE_SRC" "$RUST_SRC" "$ED/iov_iter_differential.c" \
  > "$WORK/input-hashes.txt"

for obj in "$WORK/iov_iter-oracle-harness.o" "$WORK/iov_iter-rust-harness.o"; do
  objcopy \
    --remove-section=.export_symbol \
    --remove-section=.rela.export_symbol \
    --remove-section=.discard.addressable \
    --remove-section=.rela.discard.addressable \
    "$obj" 2>/dev/null || true
  # Unlike the rhashtable harness there are no cli/sti instructions to patch:
  # SMAP stac/clac exist only in inactive .altinstr_replacement records here.
  if objdump -dr --no-show-raw-insn "$obj" | grep -Eq '^[[:space:]]*[0-9a-f]+:[[:space:]]+(cli|sti)$'; then
    echo "unexpected privileged cli/sti instruction in $obj" >&2
    exit 2
  fi
  # runtime_const immediates are normally patched once by kernel boot.  Perform
  # the equivalent validation-copy-only patch from the upstream placeholder to
  # the four-level x86 user ceiling so negative access_ok vectors exercise the
  # real range test rather than the intentionally enormous placeholder.
  OBJ="$obj" python3 - <<'PYPATCH'
import os
p = os.environ['OBJ']
blob = bytearray(open(p, 'rb').read())
old = (0x0123456789abcdef).to_bytes(8, 'little')
new = (0x00007ffffffff000).to_bytes(8, 'little')
count = 0
pos = 0
while True:
    at = blob.find(old, pos)
    if at < 0:
        break
    blob[at:at + 8] = new
    count += 1
    pos = at + 8
if count == 0:
    raise SystemExit(f'{p}: no USER_PTR_MAX placeholder immediates found')
open(p, 'wb').write(blob)
print(f'{os.path.basename(p)} user-ptr-max-patches={count}')
PYPATCH
done

gcc -O2 -g -fno-omit-frame-pointer -fno-stack-protector -Wall -Wextra -Werror \
  -c "$ED/iov_iter_differential.c" -o "$WORK/iov_iter_differential.o"

link_one() {
  local obj="$1" out="$2"
  gcc -no-pie -O2 "$obj" "$WORK/iov_iter_differential.o" -o "$out"
}
link_one "$WORK/iov_iter-oracle-harness.o" "$WORK/iov_iter-oracle"
link_one "$WORK/iov_iter-rust-harness.o" "$WORK/iov_iter-rust"

set +e
timeout 30 "$WORK/iov_iter-oracle" > "$WORK/oracle.out" 2> "$WORK/oracle.err"
oracle_rc=$?
timeout 30 "$WORK/iov_iter-rust" > "$WORK/rust.out" 2> "$WORK/rust.err"
rust_rc=$?
set -e
printf 'oracle_rc=%s rust_rc=%s\n' "$oracle_rc" "$rust_rc" | tee "$WORK/execution.rc"
if [ "$oracle_rc" -ne 0 ] || [ "$rust_rc" -ne 0 ]; then
  echo "harness execution failure" >&2
  echo "oracle stderr:" >&2; cat "$WORK/oracle.err" >&2
  echo "rust stderr:" >&2; cat "$WORK/rust.err" >&2
  exit 2
fi
set +e
diff -u "$WORK/oracle.out" "$WORK/rust.out" > "$WORK/differential.diff"
diff_rc=$?
set -e
printf 'diff_rc=%s output_lines=%s\n' "$diff_rc" "$(wc -l < "$WORK/oracle.out")" \
  | tee -a "$WORK/execution.rc"
if [ "$diff_rc" -eq 0 ]; then
  echo "DIFFERENTIAL_MATCH=1"
  tail -1 "$WORK/oracle.out"
else
  echo "DIFFERENTIAL_MATCH=0"
  head -120 "$WORK/differential.diff"
  exit 3
fi
