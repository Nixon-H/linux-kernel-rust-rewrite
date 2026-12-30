#!/bin/bash
# Reproduce the validation-only test_xarray_rust.ko used for wave-6 boot
# evidence.  This does not alter the kernel build: CONFIG_TEST_XARRAY=y means
# the same transcription object is already linked built-in, but its module
# entry points are deliberately localized for built-in composition.  For the
# oracle test harness we copy that object, re-globalize only init_module and
# cleanup_module, and link it with the kernel's already generated modpost
# metadata object.  The test object's xarray undefined references remain the
# upstream exported interface and resolve against the kernel under test.
set -euo pipefail
BUILD=/home/nixon/kernel-build-env/build
OUT=${1:-/tmp/xarray-testmod-repro}
mkdir -p "$OUT"
cp "$BUILD/lib/test_xarray_rust.o" "$OUT/test_xarray_main.o"
objcopy --globalize-symbol init_module --globalize-symbol cleanup_module \
    "$OUT/test_xarray_main.o"
cd "$BUILD"
ld.lld -r -m elf_x86_64 -z noexecstack --build-id=sha1 \
    --force-group-allocation -T ./scripts/module.lds \
    -o "$OUT/test_xarray_rust.ko" \
    "$OUT/test_xarray_main.o" lib/test_xarray.mod.o .module-common.o
printf '%s\n' "$OUT/test_xarray_rust.ko"
