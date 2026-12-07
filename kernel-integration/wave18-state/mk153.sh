#!/bin/bash
set -e
K=/home/ubuntu/kernel2
OUT=/home/ubuntu/w18/0153-rtc-lib-rust.patch
bash /home/ubuntu/w18/mkpatch_list.sh "$OUT" drivers/rtc/lib
# append bindings_helper change
mkdir -p /tmp/hb/a/rust/bindings /tmp/hb/b/rust/bindings
sed '/#include <linux\/rtc.h>/d' "$K/rust/bindings/bindings_helper.h" > /tmp/hb/a/rust/bindings/bindings_helper.h
cp "$K/rust/bindings/bindings_helper.h" /tmp/hb/b/rust/bindings/bindings_helper.h
(cd /tmp/hb && diff -u a/rust/bindings/bindings_helper.h b/rust/bindings/bindings_helper.h | sed -e 's|a/|a/|' -e 's|b/|b/|') >> "$OUT" || true
grep -c '^+++ b/' "$OUT"
