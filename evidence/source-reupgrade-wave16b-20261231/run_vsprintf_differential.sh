#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust
# vsprintf object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/wave16b-vsprintf-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/vsprintf.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/vsprintf.o" "$OUT/vsprintf-oracle.o"
cp "$OUT/vsprintf.c.o" "$OUT/vsprintf-rust.o"

rename_common() {
    local obj=$1 prefix=$2
    local args=()
    local sym
        for sym in \
            hash_pointers_finalize kptr_restrict no_hash_pointers num_to_str \
            ptr_to_hashval scnprintf simple_strtol simple_strtoll simple_strtoul \
            simple_strtoull snprintf sprintf sscanf vscnprintf vsnprintf vsprintf \
            vsscanf; do
            args+=(--redefine-sym "$sym=${prefix}_${sym}")
        done
    # oracle-local init/policy objects used for semantic validation
    args+=(
        --redefine-sym vsprintf_init_hashval=${prefix}_init_hashval
        --redefine-sym fill_ptr_key=${prefix}_fill_ptr_key
        --redefine-sym hash_pointers_mode_parse=${prefix}_hash_mode_parse
        --redefine-sym no_hash_pointers_enable=${prefix}_no_hash_enable
        --redefine-sym debug_boot_weak_hash_enable=${prefix}_debug_weak_enable
        --redefine-sym hash_pointers_mode=${prefix}_hash_pointers_mode
        --redefine-sym debug_boot_weak_hash=${prefix}_debug_boot_weak_hash
        --redefine-sym filled_random_ptr_key=${prefix}_filled_random_ptr_key
        --globalize-symbol ${prefix}_init_hashval
        --globalize-symbol ${prefix}_fill_ptr_key
        --globalize-symbol ${prefix}_hash_mode_parse
        --globalize-symbol ${prefix}_no_hash_enable
        --globalize-symbol ${prefix}_debug_weak_enable
        --globalize-symbol ${prefix}_hash_pointers_mode
        --globalize-symbol ${prefix}_debug_boot_weak_hash
        --globalize-symbol ${prefix}_filled_random_ptr_key
    )
    objcopy "${args[@]}" "$obj"
}

rename_common "$OUT/vsprintf-oracle.o" oracle
rename_common "$OUT/vsprintf-rust.o" rust

gcc -O2 -mno-sse -mno-sse2 -mno-mmx -fno-builtin -Wall -Wextra -Werror \
    -Wno-unused-function -Wno-unused-variable -no-pie \
    -o "$OUT/vsprintf-differential" \
    "$HERE/vsprintf_differential.c" \
    "$OUT/vsprintf-oracle.o" \
    "$OUT/vsprintf-rust.o"
setarch -R "$OUT/vsprintf-differential"
