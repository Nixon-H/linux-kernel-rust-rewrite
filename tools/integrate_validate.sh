#!/bin/bash
source /home/nixon/kernel-build-env/local-scripts/env.sh
export RUSTUP_TOOLCHAIN=1.100.1
export RUSTC_BOOTSTRAP=1
# integrate_validate.sh — full pipeline: verify → integrate → rebuild → boot → report
# usage: integrate_validate.sh <unit-path> [<unit-path>...]
# unit-path like: drivers/tty/vt/ucs (no extension)
set -u
cd /home/nixon/linux-kernel-rust-rewrite
LOG=/tmp/integrate-validate.log
echo "═══ integrate_validate start: $*" > $LOG
PASS=(); FAIL=()

# stage 1: independent verification of each unit
for u in "$@"; do
    b=$(basename "$u")
    s=/tmp/iv-$(echo "$b" | tr -cd 'a-z0-9')
    mkdir -p "$s"
    if ! python3 tools/compile_genuine_port.py "kernel-rust/$u.c.rs" "$s" >> $LOG 2>&1; then
        echo "FAIL compile: $u" | tee -a $LOG; FAIL+=("$u:compile"); continue
    fi
    mig=/home/nixon/kernel-build-env/build/$u.o
    if [ -f "$mig" ]; then
        v=$(python3 tools/oracle_interface_diff.py "$mig" "$s/$b.c.o" 2>/dev/null | tail -1)
        if [ "$v" != "VERDICT: MATCH" ]; then
            echo "FAIL migration-oracle: $u" | tee -a $LOG; FAIL+=("$u:oracle"); continue
        fi
    fi
    PASS+=("$u")
    echo "VERIFIED: $u" | tee -a $LOG
done
echo "stage1: ${#PASS[@]} verified, ${#FAIL[@]} failed" | tee -a $LOG
[ ${#PASS[@]} -eq 0 ] && exit 1

# stage 2: integrate
for u in "${PASS[@]}"; do
    bash /tmp/integrate-batch.sh "$u" >> $LOG 2>&1
done
echo "stage2: integrated" | tee -a $LOG

# stage 3: rebuild kernel
source /home/nixon/kernel-build-env/local-scripts/env.sh 2>/dev/null
if ! make -C /home/nixon/kernel-build-env/tree O=/home/nixon/kernel-build-env/build -j4 >> $LOG 2>&1; then
    echo "FAIL kernel-build" | tee -a $LOG; exit 1
fi
echo "stage3: kernel built" | tee -a $LOG

# stage 4: boot validate
timeout 600 bash /home/nixon/kernel-build-env/local-scripts/run_qemu_rootless.sh \
    /home/nixon/kernel-build-env/build/arch/x86/boot/bzImage /tmp/iv-boot.log 300 1024 2 >> $LOG 2>&1
ok=$(grep -c "INITRAMFS_TESTS_COMPLETE" /tmp/iv-boot.log 2>/dev/null)
notok=$(grep -cE "^not ok" /tmp/iv-boot.log 2>/dev/null)
echo "stage4: boot completion=$ok not-ok-lines=$notok" | tee -a $LOG

# stage 5: extract batch suite results
echo "stage5 suite results:" | tee -a $LOG
grep -oE "# [a-z0-9_]+_rust: pass:[0-9]+ fail:[0-9]+" /tmp/iv-boot.log 2>/dev/null | sort -u | tee -a $LOG
cp /tmp/iv-boot.log evidence/boot-integration-$(date +%H%M).log 2>/dev/null
echo "═══ integrate_validate done: PASS=${#PASS[@]} FAIL=${#FAIL[@]}" | tee -a $LOG
