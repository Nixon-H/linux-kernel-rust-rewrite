#!/bin/bash
set -e
K=/home/ubuntu/kernel2
OUT=/home/ubuntu/w18/0154-bindings-pps.patch
mkdir -p /tmp/hb2/a/rust/bindings /tmp/hb2/b/rust/bindings
sed '/#include <linux\/pps_kernel.h>/d' "$K/rust/bindings/bindings_helper.h" > /tmp/hb2/a/rust/bindings/bindings_helper.h
cp "$K/rust/bindings/bindings_helper.h" /tmp/hb2/b/rust/bindings/bindings_helper.h
(cd /tmp/hb2 && diff -u a/rust/bindings/bindings_helper.h b/rust/bindings/bindings_helper.h) > "$OUT" || true
wc -l "$OUT"
