#!/bin/bash
set -e
K=/home/ubuntu/kernel2
OUT=/home/ubuntu/w18/0156-bindgen-i915-include.patch
rm -rf /tmp/mk156; mkdir -p /tmp/mk156/a/rust /tmp/mk156/b/rust /tmp/mk156/a/rust/bindings /tmp/mk156/b/rust/bindings
cp /home/ubuntu/w18/rust-Makefile.bak /tmp/mk156/a/rust/Makefile
cp "$K/rust/Makefile" /tmp/mk156/b/rust/Makefile
sed '/#include "..\/..\/drivers\/gpu\/drm\/i915\/i915_drv.h"/d' "$K/rust/bindings/bindings_helper.h" > /tmp/mk156/a/rust/bindings/bindings_helper.h
cp "$K/rust/bindings/bindings_helper.h" /tmp/mk156/b/rust/bindings/bindings_helper.h
(cd /tmp/mk156 && diff -u a/rust/Makefile b/rust/Makefile; diff -u a/rust/bindings/bindings_helper.h b/rust/bindings/bindings_helper.h) > "$OUT" || true
grep -c '^+++ b/' "$OUT"
