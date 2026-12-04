#!/bin/sh
# Positive/negative-control validation for the em28xx media-device fault-injection fix.
# This mutates only the cached upstream kernel tree and always attempts to restore the fixed,
# non-test-fixture source state before exiting.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
KSRC="${1:-$ROOT/.cache/linux-7.3.7}"
KOUT="${2:-$ROOT/.cache/kernel-build}"
PATCH_FILE="$ROOT/kernel-integration/fixes/0001-media-em28xx-null-media-device.patch"
FIXTURE="$ROOT/kernel-integration/test-fixtures/em28xx-force-media-allocation-failure.patch"
EVIDENCE="$ROOT/.cache/media-fix-evidence.txt"

apply_patch() {
    if patch -d "$KSRC" -p1 --dry-run <"$1" >/dev/null 2>&1; then
        patch -d "$KSRC" -p1 <"$1" >/dev/null
    elif ! patch -d "$KSRC" -p1 -R --dry-run <"$1" >/dev/null 2>&1; then
        echo "patch neither applies nor is already applied: $1" >&2
        return 1
    fi
}

remove_patch() {
    if patch -d "$KSRC" -p1 -R --dry-run <"$1" >/dev/null 2>&1; then
        patch -d "$KSRC" -p1 -R <"$1" >/dev/null
    elif ! patch -d "$KSRC" -p1 --dry-run <"$1" >/dev/null 2>&1; then
        echo "patch neither reverses nor is already absent: $1" >&2
        return 1
    fi
}

restore_tree() {
    remove_patch "$FIXTURE" >/dev/null 2>&1 || true
    "$ROOT/scripts/apply_kernel_fixes.sh" "$KSRC" >/dev/null 2>&1 || true
}
trap restore_tree EXIT

build() {
    if [ "${1:-}" = unpatched ]; then
        SKIP_KERNEL_FIXES=1 REPRO_CONFIG=1 "$ROOT/scripts/build_kernel.sh" "$KSRC" "$KOUT" >"$ROOT/.cache/media-fix-build.log" 2>&1
    else
        REPRO_CONFIG=1 "$ROOT/scripts/build_kernel.sh" "$KSRC" "$KOUT" >"$ROOT/.cache/media-fix-build.log" 2>&1
    fi
}

run_repro() {
    set +e
    "$ROOT/scripts/run_qemu_media_repro.sh" "$KOUT" >"$ROOT/.cache/media-fix-qemu.out" 2>&1
    rc=$?
    set -e
    cp "$ROOT/.cache/qemu-media-repro.log" "$1"
    return "$rc"
}

: >"$EVIDENCE"

# Negative control: patched kernel should survive the targeted media-device allocation failure.
"$ROOT/scripts/apply_kernel_fixes.sh" "$KSRC" >/dev/null
apply_patch "$FIXTURE"
build patched
set +e
run_repro "$ROOT/.cache/qemu-media-patched.log"
patched_rc=$?
set -e
echo "patched_rc=$patched_rc" | tee -a "$EVIDENCE"
if [ "$patched_rc" -ne 0 ]; then
    echo "patched kernel did not complete the reproducer run" | tee -a "$EVIDENCE"
    exit 1
fi

# Positive control: revert only the actual fix, keep the test fault fixture, and require the original crash signature.
remove_patch "$PATCH_FILE"
build unpatched
set +e
run_repro "$ROOT/.cache/qemu-media-unpatched.log"
unpatched_rc=$?
set -e
echo "unpatched_rc=$unpatched_rc" | tee -a "$EVIDENCE"
if [ "$unpatched_rc" -ne 10 ]; then
    echo "unpatched positive control did not reproduce the expected crash" | tee -a "$EVIDENCE"
    exit 1
fi

# Restore and validate the final patched tree with the same fault fixture.
apply_patch "$PATCH_FILE"
build patched
set +e
run_repro "$ROOT/.cache/qemu-media-final.log"
final_rc=$?
set -e
echo "final_patched_rc=$final_rc" | tee -a "$EVIDENCE"
if [ "$final_rc" -ne 0 ]; then
    exit 1
fi

# Remove the test-only allocation-failure fixture from the disposable kernel tree.
remove_patch "$FIXTURE"

echo "media_fix_validation=passed" | tee -a "$EVIDENCE"
