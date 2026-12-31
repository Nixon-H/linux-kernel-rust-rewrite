#!/bin/bash
# Host-only differential harness driver.  The object copies are validation-only
# and never participate in the kernel build.
set -euo pipefail
ED="$(cd "$(dirname "$0")" && pwd)"
WORK="$ED/host-differential"
mkdir -p "$WORK"
ORACLE_SRC=/home/nixon/kernel-build-env/build/kernel/time/timer.o
RUST_SRC="$ED/oracle-objects/timer-rust-standalone.o"

cp "$ORACLE_SRC" "$WORK/timer-oracle-harness.o"
cp "$RUST_SRC" "$WORK/timer-rust-harness.o"
for obj in "$WORK/timer-oracle-harness.o" "$WORK/timer-rust-harness.o"; do
  # Validation copies drop link-only export/addressability metadata so the
  # cacheline-only jiffies_64 definition can be replaced by harness storage.
  # This keeps CPU0 timer_bases and CPU1 padding adjacent in the linked image.
  objcopy \
    --remove-section=.export_symbol \
    --remove-section=.rela.export_symbol \
    --remove-section=.discard.addressable \
    --remove-section=.rela.discard.addressable \
    "$obj" 2>/dev/null || true
  objcopy --strip-symbol=jiffies_64 "$obj" 2>/dev/null || true
  objcopy \
    --remove-section=.data..cacheline_aligned \
    --globalize-symbol=calc_wheel_index \
    --globalize-symbol=run_timer_softirq \
    --globalize-symbol=timer_bases \
    "$obj"
done

gcc -O2 -g -fno-omit-frame-pointer -fno-stack-protector -Wall -Wextra \
  -c "$ED/timer_differential.c" -o "$WORK/timer_differential.o"
gcc -O2 -c "$ED/timer_padding.c" -o "$WORK/timer_padding.o"

link_one() {
  local obj="$1" out="$2"
  gcc -no-pie -O2 -pthread \
    "$obj" "$WORK/timer_padding.o" "$WORK/timer_differential.o" \
    -Wl,--defsym=cpu_number=harness_percpu_area+0x40 \
    -Wl,--defsym=this_cpu_off=harness_percpu_area+0x48 \
    -Wl,--defsym=__preempt_count=harness_percpu_area+0x50 \
    -Wl,--defsym=const_current_task=harness_percpu_area+0x58 \
    -o "$out"
}
link_one "$WORK/timer-oracle-harness.o" "$WORK/timer-oracle"
link_one "$WORK/timer-rust-harness.o" "$WORK/timer-rust"

"$WORK/timer-oracle" > "$WORK/oracle.out" 2> "$WORK/oracle.err"
oracle_rc=$?
"$WORK/timer-rust" > "$WORK/rust.out" 2> "$WORK/rust.err"
rust_rc=$?
echo "oracle_rc=$oracle_rc rust_rc=$rust_rc"
if [ "$oracle_rc" -ne 0 ] || [ "$rust_rc" -ne 0 ]; then
  echo "harness execution failure" >&2
  exit 2
fi
if diff -u "$WORK/oracle.out" "$WORK/rust.out" > "$WORK/differential.diff"; then
  echo "DIFFERENTIAL_MATCH=1"
  tail -1 "$WORK/oracle.out"
else
  echo "DIFFERENTIAL_MATCH=0"
  head -100 "$WORK/differential.diff"
  exit 3
fi
